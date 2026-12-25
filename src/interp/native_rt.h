/* The run-time support of `drics build` (RFC 0010, stages 1 and 2), copied at the top of every
 * C file that it emits. The binary is linked with `libdrics_rt.a` (`src/rt.rs`), the
 * interpreter's own Rust code for what has subtle semantics: float and string printing, and
 * the `Str` methods.
 *
 * Every check fails the way the VM fails: the emitter renders each diagnostic with the
 * interpreter's own renderer when it builds the program, so only the operands, or a message
 * made by `drics_rt`, are filled in here.
 *
 * Memory (RFC 0010, Section 2): a Str, a List and a boxed record, tuple or enum is a counted
 * object; the counts are plain, not atomic. Every such object is counted in `drc_live` as it
 * is made and freed, so that `DRICS_LEAK_CHECK=1` can say, at the end of a run, whether every
 * one was freed. String literals and the strings of one ASCII character are immortal: their
 * count never reaches zero. */
#include <inttypes.h>
#include <math.h>
#include <pthread.h>
#include <setjmp.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

/* `memmem` is a GNU and BSD function, not C11: glibc and musl (with `_GNU_SOURCE`, which the
 * emitted C defines), macOS and the BSDs have it; the Windows C runtime does not. Elsewhere
 * this plain search stands in: `memchr` for the first byte, then `memcmp`. */
#if defined(__linux__) || defined(__GLIBC__) || defined(__APPLE__) || defined(__FreeBSD__) || \
    defined(__NetBSD__) || defined(__OpenBSD__) || defined(__DragonFly__)
#define drc_memmem memmem
#else
static void *drc_memmem(const void *h, size_t hn, const void *n, size_t nn) {
    const unsigned char *p = (const unsigned char *)h, *q = (const unsigned char *)n;
    if (nn == 0) return (void *)p;
    while (hn >= nn) {
        const unsigned char *f = (const unsigned char *)memchr(p, q[0], hn - nn + 1);
        if (!f) return NULL;
        if (memcmp(f, q, nn) == 0) return (void *)f;
        hn -= (size_t)(f - p) + 1;
        p = f + 1;
    }
    return NULL;
}
#endif

typedef int64_t I;
typedef double F;
typedef uint8_t B;
typedef uint8_t U;

#define UNLIKELY(x) __builtin_expect(!!(x), 0)
#define COLD __attribute__((cold, noinline, noreturn))

/* ---------- drics_rt (src/rt.rs) ---------- */

typedef struct RtBuf {
    char *ptr;
    size_t len, cap;
} RtBuf;
void drc_rt_buf_free(RtBuf b);
RtBuf drc_rt_float_repr(double x);
RtBuf drc_rt_str_repr(const char *p, size_t n);
RtBuf drc_rt_str_pieces(uint32_t kind, const char *p, size_t n, const char *sep, size_t sn);
void drc_rt_pieces_free(RtBuf b);
RtBuf drc_rt_str_map(uint32_t kind, const char *p, size_t n);
RtBuf drc_rt_str_replace(const char *p, size_t n, const char *a, size_t an, const char *b, size_t bn);
void drc_rt_str_trim(const char *p, size_t n, size_t *out);
_Bool drc_rt_str_char_at(const char *p, size_t n, int64_t i, size_t *out);
uint64_t drc_rt_hash_seed(void);
_Bool drc_rt_str_contains(const char *p, size_t n, const char *q, size_t qn);
void drc_rt_str_char_range(const char *p, size_t n, int64_t from, int64_t to, size_t *out);
int64_t drc_rt_str_code(const char *p, size_t n);
_Bool drc_rt_str_is(uint32_t kind, const char *p, size_t n);
_Bool drc_rt_str_parse_int(const char *p, size_t n, int64_t *out);
int64_t drc_rt_str_index_of(const char *p, size_t n, const char *q, size_t qn);
RtBuf drc_rt_from_code(int64_t n);
RtBuf drc_rt_msg(uint32_t kind, int64_t a, int64_t b, int64_t c, double x, const char *p, size_t n);
bool drc_rt_int_pow(int64_t n, int64_t e, int64_t *out);
double drc_rt_float_math(int64_t op, double x, double y);
RtBuf drc_rt_float_fixed(double x, int64_t digits);
void drc_rt_str_trim_side(const char *p, size_t n, bool start, size_t *out);
RtBuf drc_rt_str_pad(const char *p, size_t n, int64_t len, const char *cp, size_t cn, bool start);
bool drc_rt_str_parse_float(const char *p, size_t n, double *out);
RtBuf drc_rt_args(void);
RtBuf drc_rt_read_line(bool *got);
RtBuf drc_rt_read_stdin(bool *ok);
RtBuf drc_rt_cwd(void);
RtBuf drc_rt_env_vars(void);
_Bool drc_rt_float_fits_int(double x);
void drc_rt_big_free(void *p);
void *drc_rt_big_of(int64_t n);
void *drc_rt_big_op(uint32_t op, void *a, void *b);
void *drc_rt_big_neg(void *a);
int32_t drc_rt_big_cmp(void *a, void *b);
_Bool drc_rt_big_to_int(void *a, int64_t *out);
RtBuf drc_rt_big_str(void *a);
void *drc_rt_big_parse(const char *p, size_t n);

/* ---------- failures ---------- */

/* A contract being checked (decision 4A, proofs/FINDINGS.md F-06), innermost first: a failure
 * while it runs is reported as the contract's own (R001 or R002, with the failure as a note),
 * and all the contracts checked for one call may take `DRC_CONTRACT_STEPS` steps (calls of the
 * program's functions and loop iterations) in all, as on the VM. */
typedef struct DCx {
    struct DCx *prev;
    jmp_buf jb;
} DCx;
static DCx *drc_cx = NULL;
static int64_t drc_cx_fuel = 0;
/* What stopped the innermost contract: the first line of the failure, or running out of steps. */
static char *drc_cx_text = NULL;
static size_t drc_cx_len = 0;
static int drc_cx_steps = 0;

/* The shadow call stack (0.9.25, PRODUCTION.md Section 5, "every abort prints a symbolized stack
 * trace"): a frame for each running call of a function of the program, as the VM keeps one (a
 * function literal has none), with the function's name and where it last called a function of
 * the program, as the location lines of the call site (`DSite.loc`).
 *
 * It is indexed by the call depth `d` that every function already receives (`main` runs at 1),
 * so a call costs a store at entry, at exit and at the call site, and no shared counter: 0.9.25's
 * counter made `fib` 1.5 times as slow (docs/BENCHMARKS.md). A function of the program stores
 * its name at `drc_sh[d]`, and its caller stores NULL there after the call returns (cheaper than a
 * store in the callee before it returns: `fib` 26 ms against 38); a function literal, which takes
 * a depth but has no frame, stores `drc_hole`, and NULL as it returns. So the first NULL above
 * depth 1 marks the top.
 * Contracts run at their caller's depth and store nothing; their checks put back what a
 * contract's own calls changed (`native.rs`, `call_checks` and `check_ensures`). */
#ifndef DRC_MAX_DEPTH
#define DRC_MAX_DEPTH 10000
#endif
typedef struct DFrame {
    const char *fn, *at;
} DFrame;
static DFrame drc_sh[DRC_MAX_DEPTH + 8];
static const char drc_hole[] = "";
#define DRC_PUSH(name) (drc_sh[d].fn = (name))
#define DRC_HOLE() (drc_sh[d].fn = drc_hole, drc_sh[d].at = NULL)
#define DRC_POP() (drc_sh[d].fn = NULL)

/* The frames from depth 1 to the top, packed in place at the bottom of `drc_sh` (only once the
 * program stops): a function literal's depth goes, and where it last called a function of the
 * program becomes its frame's, as on the VM, where the literal's calls are its frame's. */
static uint32_t drc_stack_pack(void) {
    uint32_t n = 0;
    for (uint32_t k = 1; k < DRC_MAX_DEPTH + 8 && drc_sh[k].fn; k++) {
        if (drc_sh[k].fn != drc_hole) drc_sh[n++] = drc_sh[k];
        else if (n > 0 && drc_sh[k].at) drc_sh[n - 1].at = drc_sh[k].at;
    }
    return n;
}

/* `file:line:col` of rendered location lines: what follows the first `-->` that starts a line
 * (after the gutter's spaces), up to the end of that line. */
static void drc_place(const char *p, size_t n, const char **at, size_t *len) {
    for (size_t i = 0; i + 4 <= n; i++) {
        if (memcmp(p + i, "--> ", 4) != 0) continue;
        size_t j = i;
        while (j > 0 && p[j - 1] == ' ') j--;
        if (j == 0 || p[j - 1] != '\n') continue;
        const char *e = memchr(p + i + 4, '\n', n - i - 4);
        *at = p + i + 4;
        *len = e ? (size_t)(e - (p + i + 4)) : n - i - 4;
        return;
    }
    *at = "?";
    *len = 1;
}

/* The stack as `Stack::render` writes it, after a failure rendered as `p`: nothing for a stack
 * of one frame; at most 50 frames, innermost first, then how many more there are. The standard
 * library's own frames are folded into the one the program called, at the innermost's place,
 * as `keep_stack` folds them. */
static int drc_is_std(const char *fn) { return strncmp(fn, "std.", 4) == 0; }
static void drc_stack_print(const char *p, size_t n, uint32_t drc_sp) {
    uint32_t total = 0;
    for (uint32_t k = drc_sp; k-- > 0;) {
        if (!(drc_is_std(drc_sh[k].fn) && k + 1 < drc_sp && drc_is_std(drc_sh[k + 1].fn))) total++;
    }
    if (total < 2) return;
    fputs("stack (innermost first):\n", stderr);
    uint32_t shown = 0;
    for (uint32_t k = drc_sp; k-- > 0 && shown < 50;) {
        const char *at;
        size_t len;
        if (k + 1 == drc_sp) drc_place(p, n, &at, &len);
        else if (drc_sh[k].at) drc_place(drc_sh[k].at, strlen(drc_sh[k].at), &at, &len);
        else at = "?", len = 1;
        const char *fn = drc_sh[k].fn;
        while (drc_is_std(fn) && k > 0 && drc_is_std(drc_sh[k - 1].fn)) fn = drc_sh[--k].fn;
        fprintf(stderr, "  %s at %.*s\n", fn, (int)len, at);
        shown++;
    }
    if (total > shown) fprintf(stderr, "  \xe2\x80\xa6 and %u more\n", (unsigned)(total - shown));
}

/* A failure, rendered: printed, and the program stops; or, while a contract is checked,
 * handed to that contract's check. Program output is buffered, and flushed first. */
COLD static void drc_die(const char *p, size_t n) {
    if (drc_cx) {
        const char *nl = memchr(p, '\n', n);
        size_t k = nl ? (size_t)(nl - p) : n;
        free(drc_cx_text);
        drc_cx_text = malloc(k + 1);
        if (!drc_cx_text) k = 0;
        else {
            memcpy(drc_cx_text, p, k);
            drc_cx_text[k] = 0;
        }
        drc_cx_len = k;
        drc_cx_steps = 0;
        longjmp(drc_cx->jb, 1);
    }
    fflush(stdout);
    uint32_t sp = drc_stack_pack();
    if (sp >= 2 && n >= 2 && p[n - 1] == '\n' && p[n - 2] == '\n') {
        /* The stack goes before the blank line that ends the failure. */
        fwrite(p, 1, n - 1, stderr);
        drc_stack_print(p, n, sp);
        fputc('\n', stderr);
    } else {
        fwrite(p, 1, n, stderr);
    }
    fflush(stderr);
    exit(1);
}

/* The pieces of a failure, joined, to `drc_die`. */
COLD static void drc_die3(const char *a, const char *b, size_t bn, const char *c) {
    size_t an = strlen(a), cn = strlen(c);
    char *t = malloc(an + bn + cn + 1);
    if (!t) {
        drc_die(a, an);
    }
    memcpy(t, a, an);
    memcpy(t + an, b, bn);
    memcpy(t + an + bn, c, cn);
    drc_die(t, an + bn + cn);
}

/* A step of a contract being checked; past the limit, the contract is stopped. */
COLD static void drc_cx_out(void) {
    drc_cx_steps = 1;
    longjmp(drc_cx->jb, 1);
}
static inline void drc_step(void) {
    if (UNLIKELY(drc_cx != NULL) && --drc_cx_fuel < 0) drc_cx_out();
}

COLD static void drc_fail(const char *text) { drc_die(text, strlen(text)); }

/* R003 for `+ - * / %`: `pre` and `post` are the rendered diagnostic around its message. */
COLD static void drc_ovf(I a, char op, I b, const char *pre, const char *post) {
    char t[128];
    int n = snprintf(t, sizeof t, "integer overflow: %" PRId64 " %c %" PRId64 " does not fit in Int", a, op, b);
    drc_die3(pre, t, (size_t)n, post);
}

/* R010: a range larger than the limit. */
COLD static void drc_range(I a, I b, const char *pre, const char *mid, const char *post) {
    char t[128];
    int n = snprintf(t, sizeof t, "range(%" PRId64 ", %" PRId64 ")", a, b);
    size_t mn = strlen(mid);
    char *u = malloc((size_t)n + mn + 1);
    if (!u) drc_die3(pre, t, (size_t)n, post);
    memcpy(u, t, (size_t)n);
    memcpy(u + n, mid, mn);
    drc_die3(pre, u, (size_t)n + mn, post);
}

/* A failure whose message `drics_rt` made (`drc_rt_msg`), between `pre` and `post`. */
COLD static void drc_fail_msg(RtBuf m, const char *pre, const char *post) {
    drc_die3(pre, m.ptr, m.len, post);
}

/* A failure whose message is in the buffer `m`, between `pre` and `post`. */
typedef struct DBuf DBuf;
COLD static void drc_fail_buf(DBuf *m, const char *pre, const char *post);

COLD static void drc_oom(void) {
    fflush(stdout);
    fputs("drics: out of memory\n", stderr);
    exit(1);
}

#define DRC_ADD(dst, a, b, pre, post)                                         \
    do {                                                                      \
        I x_ = (a), y_ = (b);                                                 \
        if (UNLIKELY(__builtin_add_overflow(x_, y_, &(dst)))) drc_ovf(x_, '+', y_, pre, post); \
    } while (0)
#define DRC_SUB(dst, a, b, pre, post)                                         \
    do {                                                                      \
        I x_ = (a), y_ = (b);                                                 \
        if (UNLIKELY(__builtin_sub_overflow(x_, y_, &(dst)))) drc_ovf(x_, '-', y_, pre, post); \
    } while (0)
#define DRC_MUL(dst, a, b, pre, post)                                         \
    do {                                                                      \
        I x_ = (a), y_ = (b);                                                 \
        if (UNLIKELY(__builtin_mul_overflow(x_, y_, &(dst)))) drc_ovf(x_, '*', y_, pre, post); \
    } while (0)
/* `/` and `%`: R004 on a zero divisor, then R003 on the one quotient that overflows. */
#define DRC_DIV(dst, a, b, zero, pre, post)                                   \
    do {                                                                      \
        I x_ = (a), y_ = (b);                                                 \
        if (UNLIKELY(y_ == 0)) drc_fail(zero);                                \
        if (UNLIKELY(x_ == INT64_MIN && y_ == -1)) drc_ovf(x_, '/', y_, pre, post); \
        (dst) = x_ / y_;                                                      \
    } while (0)
#define DRC_REM(dst, a, b, zero, pre, post)                                   \
    do {                                                                      \
        I x_ = (a), y_ = (b);                                                 \
        if (UNLIKELY(y_ == 0)) drc_fail(zero);                                \
        if (UNLIKELY(x_ == INT64_MIN && y_ == -1)) drc_ovf(x_, '%', y_, pre, post); \
        (dst) = x_ % y_;                                                      \
    } while (0)

static inline F drc_fb(uint64_t bits) {
    F x;
    memcpy(&x, &bits, sizeof x);
    return x;
}

/* Rust's `f64::total_cmp`, which orders Floats inside lists, tuples and records. */
static inline int drc_total_cmp(F a, F b) {
    int64_t x, y;
    memcpy(&x, &a, sizeof x);
    memcpy(&y, &b, sizeof y);
    x ^= (int64_t)(((uint64_t)(x >> 63)) >> 1);
    y ^= (int64_t)(((uint64_t)(y >> 63)) >> 1);
    return (x > y) - (x < y);
}

/* ---------- counted objects ---------- */

/* The heap objects alive, for the leak check at exit. */
static int64_t drc_live;

/* The exit code: 1 when `main` returned an `Err`. */
static int drc_status;

static inline void *drc_alloc(size_t n) {
    void *p = malloc(n);
    if (UNLIKELY(!p)) drc_oom();
    drc_live++;
    return p;
}

static inline void drc_free(void *p) {
    free(p);
    drc_live--;
}

static inline void *drc_realloc_raw(void *p, size_t n) {
    void *q = realloc(p, n);
    if (UNLIKELY(!q)) drc_oom();
    return q;
}

/* A count that never reaches zero: literals and the ASCII strings. */
#define DRC_IMMORTAL (INT64_C(1) << 62)

/* ---------- Str ---------- */

typedef struct DStr {
    int64_t rc;
    int64_t len;
    char b[];
} DStr;
typedef DStr *S;

/* `s[i]`, `slice` and `len` (0.9.26): the string indexed last and where its character `drc_ix_c`
 * starts, and the string counted last and its count, so that a loop over `s[i]`, `s.slice(i, j)`
 * or `i < s.len()` walks each character once instead of counting from the start every time.
 * Forgotten when that string is freed or changed (`drc_str_drop`, `drc_str_cat_owned`), so a new
 * string at the same address never uses them. Only strings of DRC_IX_MIN bytes or more are
 * remembered: shorter ones are quick to count, and would push out the long string a loop works
 * on (`s.slice(i, i + 1).len()`). Only the main thread runs Drics code. */
#define DRC_IX_MIN 32
static S drc_ix_s, drc_cnt_s;
static int64_t drc_ix_c, drc_ix_b, drc_cnt_n;

/* Small strings (up to 23 bytes of text) take blocks of DRC_SMALL bytes, kept on a free list
 * when freed, so the many short strings of `.split()` and `+` cost no `malloc` each. Every
 * string with a small length has a block of at least DRC_SMALL bytes (`drc_str_cat_owned` keeps
 * it so), which is what makes reusing it safe. AddressSanitizer builds use plain `malloc`, so
 * it sees every string. */
#define DRC_SMALL 40
#ifdef __SANITIZE_ADDRESS__
#define DRC_POOL 0
#else
#define DRC_POOL 1
#endif
static void *drc_small_free;

static inline S drc_str_new(int64_t len) {
    size_t need = sizeof(DStr) + (size_t)len + 1;
    S s;
    if (DRC_POOL && need <= DRC_SMALL && drc_small_free) {
        s = (S)drc_small_free;
        drc_small_free = *(void **)drc_small_free;
        drc_live++;
    } else {
        s = (S)drc_alloc(need <= DRC_SMALL ? DRC_SMALL : need);
    }
    s->rc = 1;
    s->len = len;
    s->b[len] = 0;
    return s;
}

static inline S drc_str_of(const char *p, size_t n) {
    S s = drc_str_new((int64_t)n);
    if (n) memcpy(s->b, p, n);
    return s;
}

static inline S drc_str_dup(S s) {
    s->rc++;
    return s;
}

static inline void drc_str_drop(S s) {
    if (s && --s->rc == 0) {
        if (s == drc_ix_s) drc_ix_s = NULL;
        if (s == drc_cnt_s) drc_cnt_s = NULL;
        if (DRC_POOL && sizeof(DStr) + (size_t)s->len + 1 <= DRC_SMALL) {
            *(void **)(void *)s = drc_small_free;
            drc_small_free = s;
            drc_live--;
        } else {
            drc_free(s);
        }
    }
}

/* Records, enum values and map nodes of at most DRC_BOX_MAX bytes: a free list for each size
 * rounded up to 16 bytes (0.9.26), so that building and dropping many small boxes costs no
 * `malloc` and `free` each (binary_trees, map). Every call site knows the size of its box, and
 * a box is released with the size it was made with. Plain `malloc` under AddressSanitizer, as
 * for small strings. */
#define DRC_BOX_MAX 128
static void *drc_box_free[DRC_BOX_MAX / 16 + 1];

static inline void *drc_box_alloc(size_t n) {
    size_t c = (n + 15) >> 4;
    if (DRC_POOL && c <= DRC_BOX_MAX / 16) {
        void *p = drc_box_free[c];
        if (p) {
            drc_box_free[c] = *(void **)p;
            drc_live++;
            return p;
        }
        return drc_alloc(c << 4);
    }
    return drc_alloc(n);
}

static inline void drc_box_release(void *p, size_t n) {
    size_t c = (n + 15) >> 4;
    if (DRC_POOL && c <= DRC_BOX_MAX / 16) {
        *(void **)p = drc_box_free[c];
        drc_box_free[c] = p;
        drc_live--;
        return;
    }
    drc_free(p);
}

/* The strings of one ASCII character, made once: `.chars()` of ASCII text allocates none. */
static struct {
    int64_t rc, len;
    char b[2];
} drc_ascii[128];

static void drc_ascii_init(void) {
    for (int i = 0; i < 128; i++) {
        drc_ascii[i].rc = DRC_IMMORTAL;
        drc_ascii[i].len = 1;
        drc_ascii[i].b[0] = (char)i;
        drc_ascii[i].b[1] = 0;
    }
}

/* The Str of the bytes p..p+n of another. */
static inline S drc_str_piece(const char *p, size_t n) {
    if (n == 1 && (unsigned char)p[0] < 128) return (S)(void *)&drc_ascii[(unsigned char)p[0]];
    return drc_str_of(p, n);
}

static inline S drc_rt_take(RtBuf b) {
    S s = drc_str_of(b.ptr, b.len);
    drc_rt_buf_free(b);
    return s;
}

static inline int drc_str_eq(S a, S b) {
    if (a == b) return 1;
    if (a->len != b->len) return 0;
    /* One character, as `cs[i] == "x"` compares in a tokenizer: no call (0.9.26). */
    if (a->len == 1) return a->b[0] == b->b[0];
    return memcmp(a->b, b->b, (size_t)a->len) == 0;
}

/* Rust's order on `str`: bytes, then length. The first bytes decide most comparisons. */
static inline int drc_str_cmp(S a, S b) {
    if (a->len && b->len && a->b[0] != b->b[0])
        return (unsigned char)a->b[0] < (unsigned char)b->b[0] ? -1 : 1;
    if (a->len == 1 && b->len == 1) return 0;
    int64_t n = a->len < b->len ? a->len : b->len;
    int c = n ? memcmp(a->b, b->b, (size_t)n) : 0;
    if (c) return c < 0 ? -1 : 1;
    return (a->len > b->len) - (a->len < b->len);
}

/* `a + b`. `a` is owned and given up: when it is not shared it grows in place. */
static S drc_str_cat_owned(S a, S b) {
    int64_t n = a->len + b->len;
    if (a->rc == 1) {
        /* The block grows to a power of two (0.9.26), so a string built by many `+` is moved
         * O(log n) times, not once per `+`; the allocator's realloc is then mostly a no-op. A
         * small string still has at least its DRC_SMALL bytes. */
        size_t need = sizeof(DStr) + (size_t)n + 1;
        size_t blk = DRC_SMALL;
        while (blk < need) blk *= 2;
        if (a == drc_ix_s) drc_ix_s = NULL;
        if (a == drc_cnt_s) drc_cnt_s = NULL;
        S r = (S)drc_realloc_raw(a, blk);
        memcpy(r->b + r->len, b->b, (size_t)b->len);
        r->len = n;
        r->b[n] = 0;
        return r;
    }
    S r = drc_str_new(n);
    memcpy(r->b, a->b, (size_t)a->len);
    memcpy(r->b + a->len, b->b, (size_t)b->len);
    drc_str_drop(a);
    return r;
}

/* `a + b`, both borrowed. */
static S drc_str_cat(S a, S b) {
    S r = drc_str_new(a->len + b->len);
    memcpy(r->b, a->b, (size_t)a->len);
    memcpy(r->b + a->len, b->b, (size_t)b->len);
    return r;
}

/* `.len()`: the characters of UTF-8 text are its bytes that do not continue a character. */
static inline I drc_str_chars(S s) {
    if (s == drc_cnt_s) return drc_cnt_n;
    I n = 0;
    for (int64_t i = 0; i < s->len; i++) n += ((unsigned char)s->b[i] & 0xC0) != 0x80;
    if (s->len >= DRC_IX_MIN) {
        drc_cnt_s = s;
        drc_cnt_n = n;
    }
    return n;
}

static inline int drc_str_find(S s, S q) {
    if (q->len == 0) return 1;
    if (q->len > s->len) return 0;
    /* One byte: memchr. Longer: Rust's search, as on the VM (0.9.26; glibc's memmem was
     * about 8 times slower on a long text without a match). */
    if (q->len == 1) return memchr(s->b, q->b[0], (size_t)s->len) != NULL;
    return drc_rt_str_contains(s->b, (size_t)s->len, q->b, (size_t)q->len);
}

/* ---------- text buffers, for printing and interpolation ---------- */

struct DBuf {
    char *p;
    size_t len, cap;
};

COLD static void drc_fail_buf(DBuf *m, const char *pre, const char *post) {
    drc_die3(pre, m->p, m->len, post);
}

static void drc_buf_put(DBuf *b, const char *s, size_t n) {
    if (b->len + n > b->cap) {
        size_t c = b->cap ? b->cap * 2 : 64;
        while (c < b->len + n) c *= 2;
        b->p = (char *)drc_realloc_raw(b->p, c);
        b->cap = c;
    }
    if (n) memcpy(b->p + b->len, s, n);
    b->len += n;
}

static inline void drc_buf_c(DBuf *b, const char *s) { drc_buf_put(b, s, strlen(s)); }

/* The decimal digits of `v`, written backwards into the end of `t` by hand (0.9.26: snprintf
 * was most of `to_str()`'s time); returns how many. The magnitude is unsigned, so INT64_MIN
 * prints too. */
static size_t drc_int_digits(char t[24], I v) {
    char *e = t + 24, *p = e;
    uint64_t m = v < 0 ? 0 - (uint64_t)v : (uint64_t)v;
    do {
        *--p = (char)('0' + m % 10);
        m /= 10;
    } while (m);
    if (v < 0) *--p = '-';
    return (size_t)(e - p);
}

static void drc_buf_i(DBuf *b, I v) {
    char t[24];
    size_t n = drc_int_digits(t, v);
    drc_buf_put(b, t + sizeof t - n, n);
}

static void drc_buf_f(DBuf *b, F v) {
    RtBuf r = drc_rt_float_repr(v);
    drc_buf_put(b, r.ptr, r.len);
    drc_rt_buf_free(r);
}

static inline void drc_buf_b(DBuf *b, B v) { drc_buf_c(b, v ? "true" : "false"); }

static inline void drc_buf_u(DBuf *b, U v) {
    (void)v;
    drc_buf_c(b, "()");
}

static inline int drc_eq_u(U a, U b) {
    (void)a;
    (void)b;
    return 1;
}
static inline int drc_eq_i(I a, I b) { return a == b; }
static inline int drc_eq_f(F a, F b) { return a == b; }
static inline int drc_cmp_i(I a, I b) { return (a > b) - (a < b); }
static inline int drc_cmp_u(U a, U b) {
    (void)a;
    (void)b;
    return 0;
}

static inline void drc_buf_s(DBuf *b, S s) { drc_buf_put(b, s->b, (size_t)s->len); }

static void drc_buf_srepr(DBuf *b, S s) {
    RtBuf r = drc_rt_str_repr(s->b, (size_t)s->len);
    drc_buf_put(b, r.ptr, r.len);
    drc_rt_buf_free(r);
}

/* The buffer's text as a new Str; the buffer is emptied. */
static S drc_buf_str(DBuf *b) {
    S s = drc_str_of(b->p ? b->p : "", b->len);
    free(b->p);
    b->p = NULL;
    b->len = b->cap = 0;
    return s;
}

/* Prints the buffer and a newline to `f`; the buffer is emptied. */
static void drc_buf_print(DBuf *b, FILE *f) {
    drc_buf_put(b, "\n", 1);
    fwrite(b->p, 1, b->len, f);
    free(b->p);
    b->p = NULL;
    b->len = b->cap = 0;
}

static void drc_print_i(I v, FILE *f) { fprintf(f, "%" PRId64 "\n", v); }
static void drc_print_s(S s, FILE *f) {
    fwrite(s->b, 1, (size_t)s->len, f);
    fputc('\n', f);
}

static S drc_int_str(I v) {
    char t[24];
    size_t n = drc_int_digits(t, v);
    return drc_str_of(t + sizeof t - n, n);
}

/* ---------- lists: a counted header with typed items ---------- */

typedef struct DList {
    int64_t rc, len, cap;
    void *d;
} DList;

/* A new list has its first `cap` items in the same allocation, right after the header; a list
 * that grows past them moves its items to an allocation of their own. */
static DList *drc_list_new(int64_t cap, size_t es) {
    DList *l = (DList *)drc_alloc(sizeof(DList) + (size_t)cap * es);
    l->rc = 1;
    l->len = 0;
    l->cap = cap;
    l->d = (void *)(l + 1);
    return l;
}

static void drc_list_grow(DList *l, int64_t need, size_t es) {
    if (need <= l->cap) return;
    int64_t c = l->cap ? l->cap * 2 : 4;
    while (c < need) c *= 2;
    if (l->d == (void *)(l + 1)) {
        void *d = drc_realloc_raw(NULL, (size_t)c * es);
        if (l->len) memcpy(d, l->d, (size_t)l->len * es);
        l->d = d;
    } else {
        l->d = drc_realloc_raw(l->d, (size_t)c * es);
    }
    l->cap = c;
}

static void drc_list_free(DList *l) {
    if (l->d != (void *)(l + 1)) free(l->d);
    drc_free(l);
}

/* The length in bytes of the UTF-8 character that starts with the byte `c`. */
static inline int64_t drc_utf8_len(unsigned char c) {
    return c < 0x80 ? 1 : c < 0xE0 ? 2 : c < 0xF0 ? 3 : 4;
}

/* The byte where the character `i` (0 <= i) of `s` starts, or `s->len` when `s` has no more than
 * `i` characters. It starts from the start or from the last position found in the same string
 * (forward or back), whichever is nearer, and remembers where it stopped (0.9.26; `s[i]` and
 * `slice` counted from the start every time, so a loop over them was quadratic). */
static int64_t drc_str_seek(S s, int64_t i) {
    int64_t c = 0, b = 0;
    if (s == drc_ix_s && (i >= drc_ix_c ? i - drc_ix_c : drc_ix_c - i) < i) {
        c = drc_ix_c;
        b = drc_ix_b;
    }
    while (c > i) {
        b--;
        while ((s->b[b] & 0xC0) == 0x80) b--;
        c--;
    }
    while (c < i && b < s->len) {
        b += drc_utf8_len((unsigned char)s->b[b]);
        c++;
    }
    if (s->len >= DRC_IX_MIN) {
        drc_ix_s = s;
        drc_ix_c = c;
        drc_ix_b = b;
    }
    return b;
}

/* `s[i]`: the byte range of the character `i` of `s` in `o`, or 0 when there is none. */
static _Bool drc_str_char_at(S s, int64_t i, size_t o[2]) {
    if (i < 0 || i >= s->len) return 0; /* a string has no more characters than bytes */
    int64_t b = drc_str_seek(s, i);
    if (b >= s->len) return 0;
    o[0] = (size_t)b;
    o[1] = (size_t)(b + drc_utf8_len((unsigned char)s->b[b]));
    return 1;
}

/* `slice` and `slice_from`: the byte range of the characters `from..to`, which the caller has
 * checked are in bounds. */
static void drc_str_char_range(S s, int64_t from, int64_t to, size_t o[2]) {
    o[0] = (size_t)drc_str_seek(s, from);
    o[1] = (size_t)drc_str_seek(s, to);
}

/* `.code()`: the code point of a Str of one character, else -1. */
static inline I drc_str_code(S s) {
    if (s->len == 0) return -1;
    const unsigned char *p = (const unsigned char *)s->b;
    int64_t n = drc_utf8_len(p[0]);
    if (n != s->len) return -1;
    static const unsigned char mask[5] = {0, 0x7F, 0x1F, 0x0F, 0x07};
    I c = p[0] & mask[n];
    for (int64_t i = 1; i < n; i++) c = (c << 6) | (p[i] & 0x3F);
    return c;
}

/* The first `q` in the `n` bytes at `p`, or NULL: `memchr` for one byte, else `drc_memmem`. */
static inline const char *drc_find(const char *p, int64_t n, S q) {
    if (n < q->len) return NULL;
    if (q->len == 1) return (const char *)memchr(p, (unsigned char)q->b[0], (size_t)n);
    return (const char *)drc_memmem(p, (size_t)n, q->b, (size_t)q->len);
}

/* The items of `s` that `kind` cuts it into (`text::pieces`), as a List<Str>. */
static DList *drc_str_pieces(uint32_t kind, S s, S sep) {
    if (kind == 0 && sep && sep->len > 0) {
        /* `.split(sep)`: a match of valid UTF-8 in valid UTF-8 is at character boundaries, so
         * bytes give Rust's `str::split` exactly. */
        DList *l = drc_list_new(4, sizeof(S));
        int64_t at = 0;
        for (;;) {
            const char *m = drc_find(s->b + at, s->len - at, sep);
            int64_t end = m ? (int64_t)(m - s->b) : s->len;
            if (l->len == l->cap) drc_list_grow(l, l->len + 1, sizeof(S));
            ((S *)l->d)[l->len++] = drc_str_piece(s->b + at, (size_t)(end - at));
            if (!m) break;
            at = end + sep->len;
        }
        return l;
    }
    if (kind == 1) {
        /* `.chars()` */
        DList *l = drc_list_new(s->len, sizeof(S));
        int64_t n = 0;
        for (int64_t i = 0; i < s->len; n++) {
            int64_t k = drc_utf8_len((unsigned char)s->b[i]);
            ((S *)l->d)[n] = drc_str_piece(s->b + i, (size_t)k);
            i += k;
        }
        l->len = n;
        return l;
    }
    RtBuf r = drc_rt_str_pieces(kind, s->b, (size_t)s->len, sep ? sep->b : "", sep ? (size_t)sep->len : 0);
    size_t *at = (size_t *)(void *)r.ptr;
    int64_t n = (int64_t)(r.len / 2);
    DList *l = drc_list_new(n, sizeof(S));
    S *d = (S *)l->d;
    for (int64_t i = 0; i < n; i++) d[i] = drc_str_piece(s->b + at[2 * i], at[2 * i + 1] - at[2 * i]);
    l->len = n;
    drc_rt_pieces_free(r);
    return l;
}

/* ---------- function values, call sites, maps and BigInt (0.9.7) ---------- */

#ifndef DRC_MAX_DEPTH
#define DRC_MAX_DEPTH 10000
#endif

/* Where a call of a function value is, for the failures only the callee can tell (R001, R009,
 * R012): the location lines of the rendered diagnostic, and the padding of its gutter. */
typedef struct DSite {
    const char *loc, *pad;
} DSite;

/* The effects as the bits of a mask, in their sorted order, so the lowest bit of a mask is
 * the first effect the VM checks. */
static const char *const drc_fx_names[5] = {"Clock", "Env", "File", "Io", "Net"};

/* A failure rendered as `render_human` renders it, at the site `s`. */
COLD static void drc_site_fail(const DSite *s, const char *code, DBuf *msg, DBuf *notes, int nn,
                               const char *fix) {
    DBuf b = {0};
    drc_buf_c(&b, "error[");
    drc_buf_c(&b, code);
    drc_buf_c(&b, "]: ");
    drc_buf_put(&b, msg->p, msg->len);
    drc_buf_c(&b, s->loc);
    for (int i = 0; i < nn; i++) {
        drc_buf_c(&b, s->pad);
        drc_buf_c(&b, " = note: ");
        drc_buf_put(&b, notes[i].p, notes[i].len);
        drc_buf_c(&b, "\n");
    }
    if (fix) {
        drc_buf_c(&b, s->pad);
        drc_buf_c(&b, " = fix: ");
        drc_buf_c(&b, fix);
        drc_buf_c(&b, "\n");
    }
    drc_buf_c(&b, "\n");
    drc_die(b.p, b.len);
}

/* The first note of a contract that could not be checked: what stopped it, or `steps`. */
static void drc_cx_note(DBuf *n, const char *steps) {
    if (drc_cx_steps) {
        drc_buf_c(n, steps);
    } else {
        drc_buf_c(n, "inside the contract: ");
        drc_buf_put(n, drc_cx_text, drc_cx_len);
    }
}

/* R012: `what` may use the effects `bad`, which the running code may not. */
COLD static void drc_fx_fail(const DSite *s, const char *what, unsigned bad) {
    DBuf m = {0};
    drc_buf_c(&m, what);
    drc_buf_c(&m, " uses effect `");
    drc_buf_c(&m, drc_fx_names[__builtin_ctz(bad)]);
    drc_buf_c(&m, "`, which the running code did not declare");
    drc_site_fail(s, "R012", &m, NULL, 0,
                  "a function value passed in may only use the effects its caller declares");
}

/* R009, for a call of a function value. */
COLD static void drc_deep_fail(const DSite *s, const char *what) {
    DBuf m = {0};
    char t[64];
    snprintf(t, sizeof t, "calls nested more than %d deep, in ", DRC_MAX_DEPTH);
    drc_buf_c(&m, t);
    drc_buf_c(&m, what);
    drc_site_fail(s, "R009", &m, NULL, 0, "check that the recursion has a base case that is reached");
}

/* A stable merge sort of the places 0..n by `c` (`sort_by`, by the keys in `x`). */
typedef int (*drc_icmp)(const void *x, int64_t i, int64_t j);
static void drc_imerge(int64_t *a, int64_t *t, int64_t n, drc_icmp c, const void *x) {
    if (n < 2) return;
    int64_t h = n / 2;
    drc_imerge(a, t, h, c, x);
    drc_imerge(a + h, t, n - h, c, x);
    if (c(x, a[h - 1], a[h]) <= 0) return;
    memcpy(t, a, sizeof(int64_t) * (size_t)h);
    int64_t i = 0, j = h, k = 0;
    while (i < h && j < n) a[k++] = c(x, a[j], t[i]) < 0 ? a[j++] : t[i++];
    while (i < h) a[k++] = t[i++];
}
static int64_t *drc_isort_new(int64_t n) {
    int64_t *a = (int64_t *)drc_realloc_raw(NULL, sizeof(int64_t) * (size_t)(n + 1));
    for (int64_t i = 0; i < n; i++) a[i] = i;
    return a;
}
static void drc_isort(int64_t *a, int64_t n, drc_icmp c, const void *x) {
    if (n < 2) return;
    int64_t *t = (int64_t *)drc_realloc_raw(NULL, sizeof(int64_t) * (size_t)(n / 2 + 1));
    drc_imerge(a, t, n, c, x);
    free(t);
}

/* The order of a B-tree node of a Map: at most DRC_BMAX keys. */
#define DRC_BT 16
#define DRC_BMAX (2 * DRC_BT - 1)

/* A BigInt: a counted handle on the interpreter's own `BigInt` (`src/bigint.rs`). */
typedef struct DBig {
    int64_t rc;
    void *n;
} DBig;
typedef DBig *G;

static G drc_big_wrap(void *n) {
    if (UNLIKELY(!n)) drc_oom();
    G g = (G)drc_alloc(sizeof(DBig));
    g->rc = 1;
    g->n = n;
    return g;
}
static inline G drc_big_dup(G x) {
    x->rc++;
    return x;
}
static inline void drc_big_drop(G x) {
    if (x && --x->rc == 0) {
        drc_rt_big_free(x->n);
        drc_free(x);
    }
}
static inline int drc_big_cmp(G a, G b) { return drc_rt_big_cmp(a->n, b->n); }
static inline int drc_big_eq(G a, G b) { return drc_rt_big_cmp(a->n, b->n) == 0; }
static void drc_buf_big(DBuf *o, G x) {
    RtBuf r = drc_rt_big_str(x->n);
    drc_buf_put(o, r.ptr, r.len);
    drc_rt_buf_free(r);
}

/* ---------- hashing, for `hashmap.HashMap` (RFC 0013 stage 2) ---------- */

/* The seed is random for each run (`drc_rt_hash_seed`, set in `main`), as in the interpreters:
 * with a fixed one, anyone who knows it could send a native server keys that all collide and
 * make every lookup walk the whole table (hash flooding). A map's order is its insertion order,
 * so the seed is never visible in a program's output. */
static uint64_t drc_hseed = UINT64_C(0x2d358dccaa6c78a5);
#define DRC_HSEED drc_hseed
#define DRC_HMUL UINT64_C(0x9e3779b97f4a7c15)

/* The finalizer of MurmurHash3: every bit of `x` reaches every bit of the result. */
static inline uint64_t drc_hmix(uint64_t x) {
    x ^= x >> 33;
    x *= UINT64_C(0xff51afd7ed558ccd);
    x ^= x >> 33;
    x *= UINT64_C(0xc4ceb9fe1a85ec53);
    x ^= x >> 33;
    return x;
}
static inline uint64_t drc_hash_i(int64_t x) { return drc_hmix((uint64_t)x ^ DRC_HSEED); }
static inline uint64_t drc_hash_bytes(const char *p, size_t n) {
    uint64_t h = DRC_HSEED ^ ((uint64_t)n * DRC_HMUL);
    while (n >= 8) {
        uint64_t w;
        memcpy(&w, p, 8);
        h = (h ^ drc_hmix(w)) * DRC_HMUL;
        p += 8;
        n -= 8;
    }
    uint64_t w = 0;
    if (n) memcpy(&w, p, n);
    return drc_hmix(h ^ w);
}
static inline uint64_t drc_hash_s(S s) { return drc_hash_bytes(s->b, (size_t)s->len); }
static uint64_t drc_hash_g(G x) {
    RtBuf r = drc_rt_big_str(x->n);
    uint64_t h = drc_hash_bytes((const char *)r.ptr, r.len);
    drc_rt_buf_free(r);
    return h;
}

/* ---------- the start ---------- */

/* `main` runs on a thread with a large stack, so that 10000 nested calls (R009) always fit,
 * whatever the C compiler makes of each frame. */
static U drc_main(uint32_t d);
static void *drc_main_thread(void *arg) {
    (void)arg;
    drc_main(1);
    return NULL;
}

/* DRICS_LEAK_CHECK=1: at the end of a run that did not fail, every counted object must have
 * been freed. A leak is a bug in `drics build`, never in the program. */
static void drc_leak_check(void) {
    const char *v = getenv("DRICS_LEAK_CHECK");
    if (v && *v && strcmp(v, "0") != 0 && drc_live != 0) {
        fflush(stdout);
        fprintf(stderr,
                "drics: leak check: %" PRId64
                " heap object(s) were not freed at exit; this is a bug in `drics build`\n",
                drc_live);
        exit(3);
    }
}

/* `exit(code)`: the output is flushed, and the leak check is skipped, since the run ends
 * in the middle (0.9.10). */
COLD __attribute__((noreturn)) static void drc_exit(int64_t code) {
    fflush(stdout);
    fflush(stderr);
    exit((int)code);
}

int main(void) {
    static char out[1 << 16];
    setvbuf(stdout, out, _IOFBF, sizeof out);
    drc_ascii_init();
    drc_hseed = drc_rt_hash_seed();
    pthread_attr_t a;
    pthread_t t;
    int ok = 0;
    if (pthread_attr_init(&a) == 0) {
        size_t sizes[] = {(size_t)1 << 30, (size_t)256 << 20, (size_t)64 << 20};
        for (int i = 0; i < 3 && !ok; i++)
            if (pthread_attr_setstacksize(&a, sizes[i]) == 0 && pthread_create(&t, &a, drc_main_thread, NULL) == 0)
                ok = 1;
        pthread_attr_destroy(&a);
    }
    if (ok)
        pthread_join(t, NULL);
    else
        drc_main(1);
    fflush(stdout);
    drc_leak_check();
    return drc_status;
}
