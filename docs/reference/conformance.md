# 10. Conformance

*The Drics Reference, 0.9.3 (rows for the paragraphs added or revised for 0.5 to 0.9.3 updated; the
other rows as in v0.2). This table maps every normative paragraph to the existing tests that exercise
it. "Tests" are the functions in `tests/language.rs` and `tests/tooling.rs` (the sandbox, `drics
capabilities`, `drics fix`, and the `drics` command itself), and, since v0.7 and v0.8,
`tests/journal.rs`, `tests/props.rs`, `tests/prove.rs` (with z3's recorded answers in `tests/smt/`)
and `tests/fmt.rs`, since 0.9.0 `tests/modules.rs`, and since 0.9.3 `tests/engines.rs` and
`tests/vm_fuzz.rs`; a test outside the first two is marked with its file (every row of modules.md is
from `tests/modules.rs` unless marked). The examples are `examples/hello.drc`, `examples/shop.drc`,
`examples/features.drc`, `examples/mistakes.drc` and, since 0.9.0, `examples/modules/`, which those
tests load. Test names were taken from the sources of December 23, 2026 (the 0.9.3 build). Eight tests
were added with this revision, to cover paragraphs that no test covered: in `tests/language.rs`,
`split_once_needs_a_separator_and_bigint_has_two_methods` and
`bigints_and_heaps_have_a_json_form_that_a_trace_refuses`; in `tests/modules.rs`,
`the_root_is_the_nearest_directory_above_the_entry_with_a_drics_toml`,
`one_file_with_a_drics_toml_is_a_program_of_modules`,
`an_error_in_one_module_stops_the_checks_that_come_after_it`, `pub_goes_only_before_fn_type_or_enum`,
`an_edit_in_a_program_of_modules_names_its_file_and_a_likely_one_says_so` and
`call_paths_name_another_modules_function_by_its_module_path`. Each has a comment naming the
paragraphs it checks.*

**Checked by `docs/reference/check_reference.py` (December 24, 2026, drics 0.9.23).** The script lists
every paragraph of every chapter, and counts one as tested when a test of `tests/*.rs` cites it, when
its row below names an existing test, when its text names an existing test (of `tests/*.rs`, or a
`#[test]` in `src/`), or when a passing example of the Reference belongs to it (index.md, "How
paragraphs are numbered and cited"). Before that day's examples: 583 paragraphs, 387 tested, 196
untested, and 5 of the 75 examples passing. After: **582 paragraphs (plus the retired
`[types.dynamic]`), 580 tested, 2 untested**, and all 268 examples passing (149 expected diagnostics
matched). The two that still need a test are `[diag.unused-codes]` (no test compares the codes of
`src/` with the table of diagnostics.md) and `[tool.prove.budget]` (no test runs out the file's 30 s
budget). The table below is the older, hand-kept map, as of 0.9.15; where it says UNTESTED, the
script's answer is the current one.

**Totals (hand-kept, 0.9.15): 496 normative paragraphs; 375 covered by at least one existing test; 121 UNTESTED.** (0.9.15: `[syntax.nesting]` and `[fn.decl.reserved]` are new and covered; `[stmt.let.pattern]`, `[stmt.loop.none]` and `[expr.match.or]` specify P009, E029 and E030, and are covered; and `[lex.str.interp.no-string]` became `[lex.str.interp.nested]`.)
(0.8.1 stated 434 paragraphs, 305 covered and 129 untested, but its table had 433 rows, 304 covered:
both totals were one too high. v0.8: 433 paragraphs, 303 covered, 130 untested. v0.6: 368, 237, 131.
v0.5: 329, 204, 125. v0.2: 299, 168, 131. v0.1: 214, 72, 142.) The 58 paragraphs new in 0.9.x are
all covered: 40 in modules.md, 3 in types.md, 3 in expressions.md, 10 in builtins.md and 2 in
tooling.md. Eight older ones became covered by 0.9.x tests: `[lex.source]`,
`[lex.keyword.predeclared]`, `[expr.precedence]`, `[expr.unary.neg]`, `[expr.unary.not]`,
`[fn.decl.unique]`, `[test.run]` and `[tool.run.json]`. The retired `[types.dynamic]` is not counted.
Paragraphs for features added in 0.3 and 0.4 (tuples, `if let`, `|` patterns, P009, E027 to E030,
R014) are not yet written, so they are not counted either.

A paragraph counts as covered only if a test runs the behavior *and* asserts its outcome (a diagnostic
code, printed output or a returned value). `features_example_tests_pass` asserts that
`examples/features.drc` checks with no diagnostics and that all its tests pass, so a behavior exercised
by an `expect` in that file counts as covered. Many covered paragraphs are covered only partly; the
notes in parentheses say which part. Most existing tests do not name the paragraph they check, as
docs/PRODUCTION.md section 2.2 requires; the eight tests added with this revision do, in a comment
(`// [mod.root]`), and tagging the others is future work.

The informative notes in diagnostics.md 9.3 and 9.4 have no IDs and are not counted.

## 10.1 Coverage table

| Paragraph | Chapter | Covered by |
|---|---|---|
| `[lex.source]` | lexical.md | a_single_file_program_is_loaded_exactly_as_before, one_file_with_a_drics_toml_is_a_program_of_modules (modules.rs) |
| `[lex.whitespace]` | lexical.md | a_line_starting_with_minus_paren_or_bracket_is_a_new_statement |
| `[lex.newline]` | lexical.md | a_line_starting_with_minus_paren_or_bracket_is_a_new_statement |
| `[lex.newline.brackets]` | lexical.md | a_line_starting_with_minus_paren_or_bracket_is_a_new_statement |
| `[lex.whitespace.continuation]` | lexical.md | features_example_tests_pass (a method chain continued with `.map(` in `caesar`) |
| `[lex.comment]` | lexical.md | examples_check_cleanly |
| `[lex.ident]` | lexical.md | **UNTESTED** |
| `[lex.ident.case]` | lexical.md | enums_construct_match_and_print (variant patterns only) |
| `[lex.ident.underscore]` | lexical.md | hole_syntax_does_not_change_the_question_mark_operator_or_underscore_patterns (`let _ = x` binds; `_` as a value is a hole) |
| `[lex.keyword]` | lexical.md | **UNTESTED** |
| `[lex.keyword.not-reserved]` | lexical.md | **UNTESTED** |
| `[lex.keyword.predeclared]` | lexical.md | a_user_function_shadows_a_built_in_function_of_the_same_name, shadowing_does_not_cover_two_definitions_built_in_types_or_constructors (the constructors and the shadowing of the others) |
| `[lex.int]` | lexical.md | hello_world_with_interpolation |
| `[lex.int.range]` | lexical.md | **UNTESTED** |
| `[lex.float]` | lexical.md | **UNTESTED** |
| `[lex.bool]` | lexical.md | **UNTESTED** |
| `[lex.unit]` | lexical.md | **UNTESTED** |
| `[lex.str]` | lexical.md | hello_world_with_interpolation |
| `[lex.str.escape]` | lexical.md | **UNTESTED** |
| `[lex.str.interp]` | lexical.md | hello_world_with_interpolation, interpolation_uses_dollar_braces_and_plain_braces_are_text |
| `[lex.str.interp.nested]` | lexical.md | interpolation_uses_dollar_braces_and_plain_braces_are_text, string_literals_inside_interpolation; fmt.rs: fmt_round_trips_strings_inside_interpolations; engines.rs: strings_inside_interpolations_agree_on_every_engine; lsp.rs: lsp_finds_names_inside_strings_nested_in_interpolations (0.9.15; was `[lex.str.interp.no-string]`, L004) |
| `[lex.str.interp.unterminated]` | lexical.md | interpolation_uses_dollar_braces_and_plain_braces_are_text |
| `[lex.str.interp.empty]` | lexical.md | interpolation_uses_dollar_braces_and_plain_braces_are_text |
| `[lex.str.brace]` | lexical.md | interpolation_uses_dollar_braces_and_plain_braces_are_text |
| `[lex.str.old-interp]` | lexical.md | interpolation_uses_dollar_braces_and_plain_braces_are_text |
| `[lex.punct]` | lexical.md | hole_syntax_does_not_change_the_question_mark_operator_or_underscore_patterns (the `?name` token only) |
| `[lex.punct.rejected]` | lexical.md | syntax_errors_suggest_fixes, fix_turns_bang_into_not (tooling.rs; `not-operator`) |
| `[lex.punct.unknown]` | lexical.md | **UNTESTED** |
| `[lex.error.first]` | lexical.md | **UNTESTED** |
| `[lex.hole]` | lexical.md | hole_syntax_does_not_change_the_question_mark_operator_or_underscore_patterns |
| `[types.dynamic]` | types.md | retired in v0.5 (not counted) |
| `[types.static]` | types.md | type_errors_are_found_before_running |
| `[types.written]` | types.md | **UNTESTED** |
| `[types.inferred]` | types.md | locals_and_literal_parameters_are_inferred, empty_list_and_map_element_types_are_inferred |
| `[types.infer.local]` | types.md | locals_and_literal_parameters_are_inferred (`add`) |
| `[types.no-conversions]` | types.md | e101_gives_specific_fixes, bigint_type_errors_and_keys (`big(n)` and `.to_int()`) |
| `[types.empty]` | types.md | empty_list_and_map_element_types_are_inferred, unknown_element_types_are_w006_for_lists_and_e102_for_maps |
| `[types.try]` | types.md | question_mark_needs_the_same_error_type |
| `[types.discarded]` | types.md | values_thrown_away_are_not_type_checked |
| `[types.after-errors]` | types.md | type_errors_wait_for_the_checkers_errors, independent_mistakes_in_one_function_are_all_reported, the_same_mistake_is_still_reported_once, a_diagnostic_is_reported_once |
| `[types.fallback]` | types.md | **UNTESTED** |
| `[types.checked-points]` | types.md | declared_types_are_checked_deeply_on_assignment, enum_mistakes_are_reported (payload), unit_places_and_missing_keys (run-time half) |
| `[types.builtin]` | types.md | maps (Map), bigint_type_errors_and_keys (BigInt), heap_pops_the_smallest_and_has_value_semantics (`Heap` alone is E012) |
| `[types.int]` | types.md | **UNTESTED** |
| `[types.float]` | types.md | **UNTESTED** |
| `[types.bool]` | types.md | **UNTESTED** |
| `[types.bigint]` | types.md | bigint_agrees_with_int_on_small_values, bigint_factorial_and_powers_of_two, bigint_type_errors_and_keys |
| `[types.str]` | types.md | **UNTESTED** |
| `[types.unit]` | types.md | trailing_semicolon_discards_the_value (prints `()`) |
| `[types.list]` | types.md | **UNTESTED** |
| `[types.heap]` | types.md | heap_pops_the_smallest_and_has_value_semantics |
| `[types.option]` | types.md | **UNTESTED** |
| `[types.result]` | types.md | **UNTESTED** |
| `[types.map]` | types.md | maps, features_example_tests_pass |
| `[types.map.keys]` | types.md | map_keys_must_be_int_str_or_bool (E028), empty_list_and_map_element_types_are_inferred (E105), e105_bounds_eq_ord_and_key, bigint_type_errors_and_keys (BigInt keys), split_once_needs_a_separator_and_bigint_has_two_methods (the E028 message) |
| `[types.fn]` | types.md | closures_capture_copies, effect_variables_carry_the_effects_of_function_arguments, features_example_tests_pass |
| `[types.fn.uses-comma]` | types.md | **UNTESTED** |
| `[types.fn.effects]` | types.md | effect_rules_for_function_values (E023 in a record) |
| `[types.fn.call]` | types.md | e103_calling_something_that_is_not_a_function, calling_a_local_function_checks_the_argument_count |
| `[types.args]` | types.md | names_types_and_arity |
| `[types.unknown]` | types.md | names_types_and_arity, mistakes_example_reports_each_mistake |
| `[types.where-checked]` | types.md | **UNTESTED** |
| `[types.methods]` | types.md | e104_no_such_method_on_this_type |
| `[types.no-generics]` | types.md | **UNTESTED** |
| `[types.record]` | types.md | examples_check_cleanly, nested_assignment_and_structs, small_runtime_fixes (no fields) |
| `[types.record.toplevel]` | types.md | **UNTESTED** |
| `[types.record.no-args]` | types.md | **UNTESTED** |
| `[types.record.redefine]` | types.md | **UNTESTED** |
| `[types.record.nominal]` | types.md | **UNTESTED** |
| `[types.record.field]` | types.md | real_program_typing_bugs_are_caught, locals_and_literal_parameters_are_inferred |
| `[types.generic.params]` | types.md | generics_check_once_and_run, e105_bounds_eq_ord_and_key (E011 for a repeated parameter) |
| `[types.generic.check-once]` | types.md | generics_check_once_and_run |
| `[types.generic.call]` | types.md | generics_check_once_and_run (`id` at two types) |
| `[types.generic.invariant]` | types.md | record_type_arguments_are_invariant, enum_type_arguments_are_invariant, a_covariant_record_parameter_is_invariant_too, record_literals_in_the_differential_examples_take_their_type_arguments_from_their_use |
| `[types.generic.args]` | types.md | e106_wrong_number_of_type_arguments |
| `[types.generic.effects]` | types.md | generics_check_once_and_run, readme_generics_example_checks (`top_n`) |
| `[types.bounds]` | types.md | e105_bounds_eq_ord_and_key (`Hash` is E005) |
| `[types.bound.eq]` | types.md | e105_bounds_eq_ord_and_key, functions_cannot_be_compared_anywhere, heap_pops_the_smallest_and_has_value_semantics (`==` on heaps) |
| `[types.bound.eq.enum]` | types.md | **UNTESTED** |
| `[types.bound.ord]` | types.md | e105_bounds_eq_ord_and_key, lists_of_ord_items_are_ord_and_compare_lexicographically, bigint_type_errors_and_keys, heap_pops_the_smallest_and_has_value_semantics (a heap is not `Ord`) |
| `[types.ord.derived]` | types.md | ord_values_compare_and_pick_at_run_time |
| `[types.ord.list]` | types.md | lists_of_ord_items_are_ord_and_compare_lexicographically |
| `[types.bound.key]` | types.md | e105_bounds_eq_ord_and_key, lists_of_ord_items_are_ord_and_compare_lexicographically (lists are not `Key`), bigint_type_errors_and_keys (BigInt is) |
| `[types.bound.data]` | types.md | the_data_bound_holds_for_values_with_a_json_form (language.rs); a_type_that_is_not_data_is_e105_naming_the_field, decode_takes_its_type_from_the_context_through_the_question_mark (std.rs) |
| `[types.bound.call]` | types.md | e105_bounds_eq_ord_and_key (code only, not the message) |
| `[types.bound.fix]` | types.md | e105_bounds_eq_ord_and_key (the "add the bound" fix) |
| `[types.bound.decl]` | types.md | bounds_on_record_and_enum_type_parameters_are_enforced |
| `[types.bound.rec]` | types.md | bounds_of_a_recursive_generic_type_use_its_type_arguments, bounds_of_mutually_recursive_and_deeper_types, a_bound_of_a_non_regular_recursive_type_is_not_decided |
| `[types.match.scalar]` | types.md | **UNTESTED** |
| `[types.match.map]` | types.md | features_example_tests_pass (`word_counts` returns `Map<Str, Int>`) |
| `[types.match.list]` | types.md | **UNTESTED** |
| `[types.match.option-result]` | types.md | **UNTESTED** |
| `[types.match.record]` | types.md | **UNTESTED** |
| `[types.match.fn]` | types.md | closures_capture_copies (return value of `make_adder`), features_example_tests_pass |
| `[types.match.enum]` | types.md | enums_construct_match_and_print |
| `[types.match.param]` | types.md | generics_check_once_and_run (runs generic code) |
| `[expr.precedence]` | expressions.md | not_after_equals_is_the_operand_only (`a == not b` only) |
| `[syntax.nesting]` | expressions.md | tooling.rs: deep_nesting_is_p012_and_never_aborts, nesting_just_under_the_limit_checks_formats_and_runs (0.9.15) |
| `[expr.eval-order]` | expressions.md | evaluation_is_left_to_right (receiver before argument only) |
| `[expr.type-error]` | expressions.md | **UNTESTED** |
| `[expr.literal]` | expressions.md | hello_world_with_interpolation |
| `[expr.str.interp]` | expressions.md | hello_world_with_interpolation, shop_example_tests_pass |
| `[expr.var]` | expressions.md | names_types_and_arity, mistakes_example_reports_each_mistake, named_functions_are_values, a_user_function_shadows_a_built_in_function_of_the_same_name (`let f = big`) |
| `[expr.none]` | expressions.md | shop_example_tests_pass ("an empty order is an error") |
| `[expr.list]` | expressions.md | runtime_safety_checks, values_are_copied_not_shared |
| `[expr.call]` | expressions.md | runtime_safety_checks, a_user_function_shadows_a_built_in_function_of_the_same_name, a_for_loop_over_range_counts_as_the_built_in_did (a user `range`) |
| `[expr.call.value]` | expressions.md | calling_a_local_function_checks_the_argument_count, e103_calling_something_that_is_not_a_function |
| `[expr.apply]` | expressions.md | closures_capture_copies (`make_adder(2)(3)`), features_example_tests_pass |
| `[expr.call.unknown]` | expressions.md | names_types_and_arity |
| `[expr.call.arity]` | expressions.md | names_types_and_arity |
| `[expr.unary.neg]` | expressions.md | bigint_agrees_with_int_on_small_values, bigint_factorial_and_powers_of_two (BigInt only) |
| `[expr.unary.not]` | expressions.md | not_after_equals_is_the_operand_only (`not not true`) |
| `[expr.not.after-compare]` | expressions.md | not_after_equals_is_the_operand_only, fix_rewrites_option_patterns_on_a_result (tooling.rs; `parenthesize-not`) |
| `[expr.binary.arith]` | expressions.md | hello_world_with_interpolation, bigint_agrees_with_int_on_small_values (BigInt) |
| `[expr.binary.bigint]` | expressions.md | bigint_agrees_with_int_on_small_values, bigint_factorial_and_powers_of_two |
| `[expr.binary.overflow]` | expressions.md | runtime_safety_checks ("overflow") |
| `[expr.binary.div-zero]` | expressions.md | runtime_safety_checks ("div zero"), bigint_type_errors_and_keys (BigInt R004) |
| `[expr.binary.div-trunc]` | expressions.md | **UNTESTED** |
| `[expr.binary.float]` | expressions.md | **UNTESTED** |
| `[expr.binary.concat]` | expressions.md | **UNTESTED** |
| `[expr.binary.mixed]` | expressions.md | runtime_safety_checks ("types") |
| `[expr.compare.eq]` | expressions.md | question_mark_returns_early, shop_example_tests_pass, maps (via `expect` on maps), heap_pops_the_smallest_and_has_value_semantics (heaps), bigint_agrees_with_int_on_small_values |
| `[expr.compare.fn]` | expressions.md | functions_cannot_be_compared_anywhere |
| `[expr.compare.order]` | expressions.md | ord_values_compare_and_pick_at_run_time, e105_bounds_eq_ord_and_key, lists_of_ord_items_are_ord_and_compare_lexicographically, bigint_agrees_with_int_on_small_values |
| `[expr.compare.chain]` | expressions.md | syntax_errors_suggest_fixes |
| `[expr.logic]` | expressions.md | **UNTESTED** |
| `[expr.index]` | expressions.md | runtime_safety_checks ("bounds"), nested_assignment_and_structs |
| `[expr.index.str]` | expressions.md | strings_can_be_indexed_by_character |
| `[expr.index.map]` | expressions.md | maps (read and R013), features_example_tests_pass |
| `[expr.index.non-list]` | expressions.md | **UNTESTED** |
| `[expr.field]` | expressions.md | nested_assignment_and_structs |
| `[expr.method]` | expressions.md | evaluation_is_left_to_right |
| `[expr.method.unknown]` | expressions.md | **UNTESTED** |
| `[expr.method.receiver]` | expressions.md | **UNTESTED** |
| `[expr.method.mutating]` | expressions.md | immutable_by_default, maps (E004 for `insert`), features_example_tests_pass (pop, insert, remove), a_mutating_method_evaluates_the_receivers_indexes_first_and_once |
| `[expr.try]` | expressions.md | question_mark_returns_early, shop_example_tests_pass |
| `[expr.try.context]` | expressions.md | question_mark_needs_result_return |
| `[expr.try.no-convert]` | expressions.md | **UNTESTED** |
| `[expr.try.ensures]` | expressions.md | **UNTESTED** |
| `[expr.if]` | expressions.md | runtime_safety_checks ("deep ok"), shop_example_tests_pass |
| `[expr.if.branches]` | expressions.md | **UNTESTED** |
| `[expr.match]` | expressions.md | shop_example_tests_pass, enums_construct_match_and_print |
| `[expr.match.arm-stmt]` | expressions.md | statements_as_match_arms, compound_assignment_is_a_match_arm_body, features_example_tests_pass |
| `[expr.match.pattern]` | expressions.md | enums_construct_match_and_print, enum_mistakes_are_reported (E024) |
| `[expr.match.or]` | expressions.md | or_patterns (specified in 0.9.15) |
| `[expr.match.pattern.semantics]` | expressions.md | shop_example_tests_pass |
| `[expr.match.option-result]` | expressions.md | a_result_matched_with_option_patterns_says_it_is_a_result, option_and_result_values_mixed_up_get_the_conversion, fix_rewrites_option_patterns_on_a_result (tooling.rs) |
| `[expr.match.exhaustive]` | expressions.md | match_must_be_exhaustive, mistakes_example_reports_each_mistake, enum_mistakes_are_reported, an_irrefutable_tuple_inside_a_variant_covers_it |
| `[expr.match.exhaustive.partial]` | expressions.md | an_irrefutable_tuple_inside_a_variant_covers_it (`Ok((n, s))` covers `Ok`; `Ok((0, s))` does not) |
| `[expr.match.exhaustive.family]` | expressions.md | **UNTESTED** |
| `[expr.match.nomatch]` | expressions.md | **UNTESTED** |
| `[expr.block]` | expressions.md | runtime_safety_checks ("ok"), shop_example_tests_pass, trailing_semicolon_discards_the_value |
| `[expr.block.semicolon]` | expressions.md | trailing_semicolon_discards_the_value |
| `[expr.struct]` | expressions.md | nested_assignment_and_structs, shop_example_tests_pass |
| `[expr.struct.fields]` | expressions.md | names_types_and_arity |
| `[expr.struct.check]` | expressions.md | **UNTESTED** |
| `[expr.struct.no-struct]` | expressions.md | examples_check_cleanly (shop.drc parses `ensures match result {` and `if order.items.is_empty() {`; the rejection case is untested) |
| `[expr.lambda]` | expressions.md | closures_capture_copies, features_example_tests_pass |
| `[expr.lambda.capture]` | expressions.md | closures_capture_copies |
| `[expr.lambda.call]` | expressions.md | closures_capture_copies, features_example_tests_pass |
| `[expr.lambda.rules]` | expressions.md | break_and_continue (E019 in a literal) |
| `[expr.hole]` | expressions.md | a_hole_reports_its_type_effects_and_ranked_names, bare_underscore_is_a_hole_and_inference_gives_its_type, fmt_prints_holes (fmt.rs) |
| `[expr.hole.type]` | expressions.md | bare_underscore_is_a_hole_and_inference_gives_its_type, holes_in_contracts_allow_no_effects_and_statement_holes_say_so, a_hole_called_as_a_function_and_a_hole_whose_type_is_open |
| `[expr.hole.effects]` | expressions.md | holes_in_contracts_allow_no_effects_and_statement_holes_say_so, a_hole_reports_its_type_effects_and_ranked_names |
| `[expr.hole.scope]` | expressions.md | a_hole_reports_its_type_effects_and_ranked_names |
| `[expr.hole.suggest]` | expressions.md | a_hole_suggests_calls_only_with_allowed_effects_and_available_arguments, drics_fix_fills_a_hole_only_with_code_e031, a_hole_never_suggests_underscore |
| `[expr.hole.report]` | expressions.md | a_hole_reports_its_type_effects_and_ranked_names (the notes) |
| `[expr.hole.no-run]` | expressions.md | a_program_with_a_hole_never_runs |
| `[expr.hole.guard]` | expressions.md | a_hole_reached_at_run_time_is_r018_not_r006 |
| `[stmt.kinds]` | statements.md | **UNTESTED** |
| `[stmt.separator]` | statements.md | a_line_starting_with_minus_paren_or_bracket_is_a_new_statement, trailing_semicolon_discards_the_value |
| `[stmt.toplevel]` | statements.md | syntax_errors_suggest_fixes, pub_goes_only_before_fn_type_or_enum, e604_an_import_after_a_declaration_is_moved_up_by_fix (modules.rs) |
| `[stmt.let]` | statements.md | values_are_copied_not_shared |
| `[stmt.let.pattern]` | statements.md | tuples (E030) (specified in 0.9.15) |
| `[stmt.let.annot]` | statements.md | maps (`Map<Str, Int>` annotation) |
| `[stmt.let.scope]` | statements.md | **UNTESTED** |
| `[stmt.result-reserved]` | statements.md | result_is_a_reserved_name (parameter and `let`), e022_says_why_result_is_reserved (message), rename_result_fix (tooling.rs; the edit) |
| `[stmt.assign]` | statements.md | nested_assignment_and_structs |
| `[stmt.assign.mut]` | statements.md | immutable_by_default, mistakes_example_reports_each_mistake, closures_capture_copies (captured variable) |
| `[stmt.assign.unknown]` | statements.md | **UNTESTED** |
| `[stmt.assign.root]` | statements.md | **UNTESTED** |
| `[stmt.assign.order]` | statements.md | **UNTESTED** |
| `[stmt.assign.type]` | statements.md | **UNTESTED** |
| `[stmt.assign.declared]` | statements.md | declared_types_are_checked_deeply_on_assignment |
| `[stmt.assign.map]` | statements.md | maps, features_example_tests_pass |
| `[stmt.assign.compound]` | statements.md | compound_assignment_is_a_match_arm_body, independent_mistakes_in_one_function_are_all_reported (E004 on `+=`), a_compound_assignment_evaluates_its_index_once |
| `[stmt.assign.value-semantics]` | statements.md | **UNTESTED** |
| `[stmt.return]` | statements.md | shop_example_tests_pass ("an empty order is an error"), statements_as_match_arms, features_example_tests_pass |
| `[stmt.return.no-type]` | statements.md | return_rules |
| `[stmt.return.test]` | statements.md | **UNTESTED** |
| `[stmt.return.contract]` | statements.md | return_rules |
| `[stmt.while]` | statements.md | break_and_continue |
| `[stmt.loop.none]` | statements.md | loop_points_to_while_true (specified in 0.9.15) |
| `[stmt.break]` | statements.md | break_and_continue, statements_as_match_arms, features_example_tests_pass |
| `[stmt.continue]` | statements.md | break_and_continue, statements_as_match_arms, features_example_tests_pass |
| `[stmt.break.outside]` | statements.md | break_and_continue |
| `[stmt.for]` | statements.md | break_and_continue, features_example_tests_pass, for_takes_a_tuple_of_names |
| `[stmt.for.tuple]` | statements.md | for_takes_a_tuple_of_names (nested tuples, `_`, P010 and its fix, E101; the formatter keeps the pattern) |
| `[stmt.for.list]` | statements.md | break_and_continue (no change during the loop untested) |
| `[stmt.for.str]` | statements.md | **UNTESTED** |
| `[stmt.for.map]` | statements.md | maps |
| `[stmt.for.other]` | statements.md | **UNTESTED** |
| `[stmt.expect]` | statements.md | runtime_safety_checks ("expect") |
| `[stmt.expect.eq]` | statements.md | **UNTESTED** |
| `[stmt.expr]` | statements.md | trailing_semicolon_discards_the_value |
| `[stmt.discard]` | statements.md | trailing_semicolon_discards_the_value |
| `[stmt.unused]` | statements.md | a_line_starting_with_minus_paren_or_bracket_is_a_new_statement |
| `[stmt.dropped-result]` | statements.md | a_thrown_away_result_of_a_call_that_does_nothing_else_is_e032, a_thrown_away_pure_result_is_an_error_and_stops_the_run, assign_result_fix_for_e032 (tooling.rs) |
| `[stmt.lost-update]` | statements.md | w008_a_change_to_a_copy_that_nothing_reads_is_lost, w008_a_change_after_the_write_back_is_lost_too, w008_is_quiet_when_the_change_is_read_later |
| `[fn.decl]` | functions.md | examples_check_cleanly |
| `[fn.decl.order]` | functions.md | **UNTESTED** |
| `[fn.decl.reserved]` | functions.md | regex.rs: a_function_named_like_an_intrinsic_is_e034_and_never_takes_over_std (0.9.15) |
| `[fn.decl.unique]` | functions.md | a_user_function_shadows_a_built_in_function_of_the_same_name, shadowing_does_not_cover_two_definitions_built_in_types_or_constructors |
| `[fn.decl.no-generics]` | functions.md | generics_check_once_and_run |
| `[fn.decl.nested]` | functions.md | **UNTESTED** |
| `[fn.param]` | functions.md | **UNTESTED** |
| `[fn.param.immutable]` | functions.md | **UNTESTED** |
| `[fn.param.check]` | functions.md | **UNTESTED** |
| `[fn.return.value]` | functions.md | runtime_safety_checks ("ok") |
| `[fn.return.check]` | functions.md | **UNTESTED** |
| `[fn.return.none]` | functions.md | return_rules (E021 only; the silent Unit is untested) |
| `[fn.main]` | functions.md | hello_world_with_interpolation |
| `[fn.main.params]` | functions.md | **UNTESTED** |
| `[fn.main.call]` | functions.md | **UNTESTED** |
| `[fn.main.result]` | functions.md | main_returning_err_is_reported_by_value (return value only; exit status untested) |
| `[fn.requires]` | functions.md | runtime_safety_checks ("requires") |
| `[fn.requires.blame]` | functions.md | **UNTESTED** |
| `[fn.ensures]` | functions.md | runtime_safety_checks ("ensures") |
| `[fn.ensures.blame]` | functions.md | **UNTESTED** |
| `[fn.ensures.result]` | functions.md | result_only_in_ensures, result_is_a_reserved_name |
| `[fn.ensures.return-type]` | functions.md | **UNTESTED** |
| `[fn.contract.bool]` | functions.md | **UNTESTED** |
| `[fn.contract.pure]` | functions.md | contracts_must_be_pure, mistakes_example_reports_each_mistake, return_rules (E020) |
| `[fn.contract.errors]` | functions.md | **UNTESTED** |
| `[fn.contract.always]` | functions.md | proving_removes_no_runtime_check (prove.rs) |
| `[fn.call.order]` | functions.md | **UNTESTED** |
| `[fn.recursion.limit]` | functions.md | runtime_safety_checks ("depth", "deep ok") |
| `[fn.value]` | functions.md | named_functions_are_values, features_example_tests_pass |
| `[fn.value.return]` | functions.md | closures_capture_copies, features_example_tests_pass |
| `[fn.value-semantics]` | functions.md | values_are_copied_not_shared |
| `[fn.value-semantics.callee]` | functions.md | **UNTESTED** |
| `[fn.contract.text]` | functions.md | a_contract_split_over_lines_is_quoted_on_one_line (fmt.rs; R001, R002, R008) |
| `[fn.contract.props]` | functions.md | props_find_a_broken_ensures_and_shrink_it, props_report_overflow_bounds_division_and_callee_preconditions (props.rs) |
| `[fn.contract.props.gen]` | functions.md | correct_functions_of_every_generated_type_pass, props_are_deterministic_for_a_seed, ints_are_ordinary_unless_props_extreme (props.rs) |
| `[fn.contract.props.hints]` | functions.md | **UNTESTED** |
| `[fn.contract.props.shrink]` | functions.md | props_find_a_broken_ensures_and_shrink_it (props.rs; Int arguments only) |
| `[fn.contract.props.fuel]` | functions.md | a_function_that_does_not_finish_is_r501 (props.rs) |
| `[fn.contract.props.skip]` | functions.md | props_skip_effects_function_parameters_and_impossible_preconditions (props.rs) |
| `[fn.contract.props.meaning]` | functions.md | **UNTESTED** |
| `[fn.contract.prove]` | functions.md | abs_max_and_clamp_are_proved, a_planted_bug_gives_a_replayed_counterexample (prove.rs) |
| `[fn.contract.prove.obligations]` | functions.md | a_callees_requires_is_checked_at_each_call, safety_mode_finds_a_division_by_zero, impossible_requires_is_e512, errata_e44_e45_and_the_real_reason_for_an_unknown (prove.rs) |
| `[fn.contract.prove.fragment]` | functions.md | unsupported_constructs_say_why, records_enums_options_strings_and_lists, a_loop_leaves_unsupported_only_what_depends_on_it, a_for_over_tuples_is_a_loop_too (prove.rs) |
| `[fn.contract.prove.effects]` | functions.md | functions_with_effects_are_proved_without_running_effects (prove.rs) |
| `[fn.contract.prove.model]` | functions.md | division_follows_the_interpreter, facts_after_an_early_return_are_not_assumed_of_it, a_callees_requires_is_checked_at_each_call (prove.rs) |
| `[fn.contract.prove.results]` | functions.md | a_hard_clause_is_unknown_and_stays_a_runtime_check, unsupported_constructs_say_why, errata_e44_e45_and_the_real_reason_for_an_unknown (prove.rs; `ensures true` is proved) |
| `[fn.contract.prove.replay]` | functions.md | a_false_counterexample_is_never_reported, a_planted_bug_gives_a_replayed_counterexample, functions_with_effects_are_proved_without_running_effects, errata_e44_e45_and_the_real_reason_for_an_unknown (prove.rs; "stopped with R003 first") |
| `[fn.contract.prove.shrink]` | functions.md | counterexamples_are_small (prove.rs) |
| `[fn.contract.prove.report]` | functions.md | a_planted_bug_gives_a_replayed_counterexample (prove.rs) |
| `[fn.contract.prove.soundness]` | functions.md | a_false_counterexample_is_never_reported, facts_after_an_early_return_are_not_assumed_of_it (prove.rs; parts of the argument only: it is an argument, not a behavior) |
| `[fn.contract.prove.runtime-kept]` | functions.md | proving_removes_no_runtime_check (prove.rs) |
| `[effects.labels]` | effects.md | **UNTESTED** |
| `[effects.unknown]` | effects.md | unknown_effect_and_unused_effect |
| `[effects.duplicate]` | effects.md | **UNTESTED** |
| `[effects.uses]` | effects.md | hello_world_with_interpolation |
| `[effects.builtin]` | effects.md | printing_needs_uses_io, a_user_function_shadows_a_built_in_function_of_the_same_name (a pure `print` needs no `uses Io`) |
| `[effects.propagate]` | effects.md | effects_propagate_through_calls |
| `[effects.missing]` | effects.md | printing_needs_uses_io, mistakes_example_reports_each_mistake |
| `[effects.unused]` | effects.md | unknown_effect_and_unused_effect, mistakes_example_reports_each_mistake (suppression), hidden_effects_are_stopped_at_run_time (no W001 when W003) |
| `[effects.net]` | effects.md | **UNTESTED** |
| `[effects.everywhere]` | effects.md | **UNTESTED** |
| `[effects.var]` | effects.md | effect_variables_carry_the_effects_of_function_arguments, features_example_tests_pass |
| `[effects.var.where]` | effects.md | effect_rules_for_function_values |
| `[effects.var.call]` | effects.md | effect_variables_carry_the_effects_of_function_arguments, effect_variables_see_functions_inside_lists, effect_variables_see_functions_inside_every_container |
| `[effects.var.body]` | effects.md | effect_variables_carry_the_effects_of_function_arguments |
| `[effects.fn-value.known]` | effects.md | w003_is_retired_because_every_function_value_has_a_type, function_typed_fields_and_payloads_have_known_effects, function_literal_effects_are_inferred |
| `[effects.fn-value.join]` | effects.md | **UNTESTED** |
| `[effects.fn-value.call]` | effects.md | hidden_effects_are_stopped_at_run_time |
| `[effects.unknown-call]` | effects.md | w003_is_retired_because_every_function_value_has_a_type (retired half), unknown_effects_passed_to_a_function_parameter_warn, an_unknown_function_value_gets_one_w003 |
| `[effects.fn-type.fit]` | effects.md | effect_rules_for_function_values, returned_functions_must_fit_the_return_type, function_value_arguments_must_fit_their_written_type |
| `[effects.fn-methods]` | effects.md | effect_rules_for_function_values, split_once_slice_from_min_max_or_else_and_or_err (`or_else`) |
| `[effects.lambda]` | effects.md | effect_variables_carry_the_effects_of_function_arguments, features_example_tests_pass |
| `[effects.lambda.var]` | effects.md | **UNTESTED** |
| `[effects.contract]` | effects.md | contracts_must_be_pure |
| `[effects.runtime]` | effects.md | effect_variables_carry_the_effects_of_function_arguments, hidden_effects_are_stopped_at_run_time, effect_variables_see_functions_inside_lists |
| `[effects.runtime.check]` | effects.md | hidden_effects_are_stopped_at_run_time, effect_variables_see_functions_inside_every_container (no R012 once declared) |
| `[effects.runtime.fn-type]` | effects.md | **UNTESTED** |
| `[effects.pending]` | effects.md | **UNTESTED** |
| `[effects.sandbox]` | effects.md | a_run_that_needs_an_ungranted_effect_is_rejected_before_it_starts, the_built_ins_enforce_narrow_grants_at_run_time |
| `[effects.sandbox.roots]` | effects.md | a_run_that_needs_an_ungranted_effect_is_rejected_before_it_starts (tests on their own needs) |
| `[effects.sandbox.needs]` | effects.md | capabilities_name_each_effect_and_its_call_path, capabilities_leave_out_declared_effects_that_are_never_used, capabilities_follow_function_values |
| `[effects.sandbox.static]` | effects.md | e440_names_the_effect_the_path_and_the_grant, a_run_that_needs_an_ungranted_effect_is_rejected_before_it_starts |
| `[effects.sandbox.literal-paths]` | effects.md | literal_paths_outside_the_grant_are_reported_statically, a_denied_path_shows_where_it_really_leads_and_never_suggests_granting_dot_dot (`describe_path`) |
| `[effects.sandbox.runtime]` | effects.md | the_built_ins_enforce_narrow_grants_at_run_time, a_denied_path_shows_where_it_really_leads_and_never_suggests_granting_dot_dot |
| `[effects.sandbox.path]` | effects.md | narrow_grants_match_paths_keys_and_hosts_exactly (`..`, a sibling prefix, a link out) |
| `[effects.sandbox.path.dotdot-link]` | effects.md | **UNTESTED** |
| `[effects.sandbox.env]` | effects.md | narrow_grants_match_paths_keys_and_hosts_exactly |
| `[effects.sandbox.net]` | effects.md | narrow_grants_match_paths_keys_and_hosts_exactly (`allows_host` only; no built-in) |
| `[effects.sandbox.guarantee]` | effects.md | the console example under it (`save.drc`) |
| `[effects.sandbox.limits]` | effects.md | **UNTESTED** |
| `[effects.journal]` | effects.md | tests/journal.rs: replay_reproduces_the_run_without_touching_the_world, fakes_answer_the_tests_effects_from_a_recording |
| `[effects.journal.complete]` | effects.md | tests/journal.rs: replay_reproduces_the_run_without_touching_the_world (one program; the argument itself is not testable) |
| `[effects.journal.record]` | effects.md | tests/journal.rs: a_trace_is_versioned_and_records_call_args_result_and_effect |
| `[effects.journal.replay]` | effects.md | tests/journal.rs: replay_check_reports_the_first_divergence_as_r016_with_the_call_path |
| `[effects.journal.replay.diff]` | effects.md | tests/journal.rs: replay_diff_shows_how_the_output_changed |
| `[effects.journal.fakes]` | effects.md | tests/journal.rs: fakes_answer_the_tests_effects_from_a_recording, fakes_reuse_answers_in_order_and_start_again_for_each_test |
| `[effects.journal.sandbox]` | effects.md | tests/journal.rs: replay_and_record_go_through_the_sandbox_like_a_real_run |
| `[effects.journal.secrets]` | effects.md | **UNTESTED** |
| `[effects.journal.limits]` | effects.md | **UNTESTED** |
| `[builtins.show]` | builtins.md | values_are_copied_not_shared, nested_assignment_and_structs, enums_construct_match_and_print, maps, small_runtime_fixes, statements_as_match_arms, heap_pops_the_smallest_and_has_value_semantics (a heap), bigint_factorial_and_powers_of_two (a BigInt), bigints_and_heaps_have_a_json_form_that_a_trace_refuses, records_variants_and_fields_cross_modules (modules.rs; values of another module) |
| `[builtins.ctor]` | builtins.md | question_mark_returns_early, main_returning_err_is_reported_by_value |
| `[builtins.fn.print]` | builtins.md | hello_world_with_interpolation |
| `[builtins.fn.read_file]` | builtins.md | **UNTESTED** |
| `[builtins.fn.write_file]` | builtins.md | **UNTESTED** |
| `[builtins.fn.now_ms]` | builtins.md | **UNTESTED** |
| `[builtins.fn.env_var]` | builtins.md | **UNTESTED** |
| `[builtins.fn.range]` | builtins.md | break_and_continue |
| `[builtins.fn.minmax]` | builtins.md | ord_values_compare_and_pick_at_run_time, lists_of_ord_items_are_ord_and_compare_lexicographically (lists), bigint_agrees_with_int_on_small_values (BigInt) |
| `[builtins.fn.map]` | builtins.md | maps, features_example_tests_pass |
| `[builtins.fn.big]` | builtins.md | bigint_factorial_and_powers_of_two, bigint_type_errors_and_keys (`big(b)` is E101) |
| `[builtins.fn.heap]` | builtins.md | heap_pops_the_smallest_and_has_value_semantics (E102 and its fix, E011 for `fn Heap`) |
| `[builtins.fn.from_code]` | builtins.md | string_and_list_methods, features_example_tests_pass |
| `[builtins.fn.not-values]` | builtins.md | **UNTESTED** |
| `[builtins.method]` | builtins.md | **UNTESTED** |
| `[builtins.method.to_str]` | builtins.md | **UNTESTED** |
| `[builtins.method.to_float]` | builtins.md | **UNTESTED** |
| `[builtins.method.to_int]` | builtins.md | small_runtime_fixes, bigint_factorial_and_powers_of_two (BigInt) |
| `[builtins.method.abs]` | builtins.md | **UNTESTED** |
| `[builtins.method.len]` | builtins.md | runtime_safety_checks ("ok"), string_and_list_methods, features_example_tests_pass (Map), heap_pops_the_smallest_and_has_value_semantics (a heap) |
| `[builtins.method.is_empty]` | builtins.md | shop_example_tests_pass ("an empty order is an error"), heap_pops_the_smallest_and_has_value_semantics (a heap) |
| `[builtins.method.case]` | builtins.md | shop_example_tests_pass ("coupons are case-insensitive"), features_example_tests_pass (`lower`) |
| `[builtins.method.trim]` | builtins.md | **UNTESTED** |
| `[builtins.method.contains]` | builtins.md | **UNTESTED** |
| `[builtins.method.starts_with]` | builtins.md | string_and_list_methods (`ends_with`), features_example_tests_pass (`ends_with`) |
| `[builtins.method.split]` | builtins.md | **UNTESTED** |
| `[builtins.method.parse_int]` | builtins.md | question_mark_returns_early, statements_as_match_arms, features_example_tests_pass |
| `[builtins.method.push]` | builtins.md | values_are_copied_not_shared, immutable_by_default, break_and_continue |
| `[builtins.method.pop]` | builtins.md | features_example_tests_pass |
| `[builtins.method.insert]` | builtins.md | maps, features_example_tests_pass |
| `[builtins.method.remove]` | builtins.md | features_example_tests_pass |
| `[builtins.method.get]` | builtins.md | maps, features_example_tests_pass (Map) |
| `[builtins.method.keys-values]` | builtins.md | maps (`keys`), features_example_tests_pass (`keys`) |
| `[builtins.method.first-last]` | builtins.md | **UNTESTED** |
| `[builtins.method.reverse]` | builtins.md | **UNTESTED** |
| `[builtins.method.sort]` | builtins.md | string_and_list_methods, features_example_tests_pass, bigint_factorial_and_powers_of_two (BigInts), lists_of_ord_items_are_ord_and_compare_lexicographically (lists) |
| `[builtins.method.sum]` | builtins.md | runtime_safety_checks ("ok"), features_example_tests_pass (Floats) |
| `[builtins.method.join]` | builtins.md | features_example_tests_pass (`caesar`) |
| `[builtins.method.tests]` | builtins.md | question_mark_returns_early |
| `[builtins.method.unwrap_or]` | builtins.md | features_example_tests_pass (`word_counts`) |
| `[builtins.method.chars]` | builtins.md | string_and_list_methods, features_example_tests_pass |
| `[builtins.method.slice]` | builtins.md | string_and_list_methods, features_example_tests_pass |
| `[builtins.method.replace]` | builtins.md | string_and_list_methods, features_example_tests_pass |
| `[builtins.method.index_of]` | builtins.md | string_and_list_methods, features_example_tests_pass |
| `[builtins.method.repeat]` | builtins.md | string_and_list_methods, features_example_tests_pass |
| `[builtins.method.classify]` | builtins.md | string_and_list_methods (`is_digit`), features_example_tests_pass (`is_digit`, `is_alpha`) |
| `[builtins.method.code]` | builtins.md | string_and_list_methods, features_example_tests_pass |
| `[builtins.method.words-lines]` | builtins.md | string_and_list_methods, features_example_tests_pass (`words`) |
| `[builtins.method.fn-args]` | builtins.md | **UNTESTED** |
| `[builtins.method.map]` | builtins.md | closures_capture_copies, named_functions_are_values, features_example_tests_pass |
| `[builtins.method.filter]` | builtins.md | string_and_list_methods, features_example_tests_pass |
| `[builtins.method.fold]` | builtins.md | string_and_list_methods, features_example_tests_pass |
| `[builtins.method.any-all]` | builtins.md | features_example_tests_pass |
| `[builtins.method.find]` | builtins.md | features_example_tests_pass |
| `[builtins.method.count]` | builtins.md | features_example_tests_pass |
| `[builtins.method.sort_by]` | builtins.md | string_and_list_methods, features_example_tests_pass |
| `[builtins.method.bigint]` | builtins.md | bigint_factorial_and_powers_of_two (`to_int`), bigint_agrees_with_int_on_small_values (`to_str`), split_once_needs_a_separator_and_bigint_has_two_methods (E104 and its note) |
| `[builtins.method.parse_big]` | builtins.md | bigint_factorial_and_powers_of_two, bigint_agrees_with_int_on_small_values |
| `[builtins.method.split_once]` | builtins.md | split_once_slice_from_min_max_or_else_and_or_err, split_once_needs_a_separator_and_bigint_has_two_methods (R006) |
| `[builtins.method.slice_from]` | builtins.md | split_once_slice_from_min_max_or_else_and_or_err (R005 included) |
| `[builtins.method.minmax]` | builtins.md | split_once_slice_from_min_max_or_else_and_or_err, lists_of_ord_items_are_ord_and_compare_lexicographically, a_user_function_shadows_a_built_in_function_of_the_same_name (`[3, 1].min()` with a user `min`) |
| `[builtins.method.or_err]` | builtins.md | split_once_slice_from_min_max_or_else_and_or_err (E104 and its edit included) |
| `[builtins.method.or_else]` | builtins.md | split_once_slice_from_min_max_or_else_and_or_err (its effects included) |
| `[builtins.method.heap]` | builtins.md | heap_pops_the_smallest_and_has_value_semantics |
| `[test.decl]` | tests.md | shop_example_tests_pass |
| `[test.unique]` | tests.md | **UNTESTED** |
| `[test.uses]` | tests.md | features_example_tests_pass (`uses Io`), e610_in_a_test_says_to_declare_the_effect_and_adds_it (modules.rs; a test outside its budget) |
| `[test.body]` | tests.md | **UNTESTED** |
| `[test.return]` | tests.md | **UNTESTED** |
| `[test.try]` | tests.md | **UNTESTED** |
| `[test.expect]` | tests.md | runtime_safety_checks ("expect") (code only; notes untested) |
| `[test.pass]` | tests.md | runtime_safety_checks, shop_example_tests_pass |
| `[test.run]` | tests.md | drics_test_compact_prints_only_failures_and_the_totals (tooling.rs), the_three_module_shop_runs_and_its_tests_are_named_by_module (modules.rs) |
| `[test.isolation]` | tests.md | **UNTESTED** |
| `[test.output]` | tests.md | **UNTESTED** |
| `[test.in-file]` | tests.md | **UNTESTED** |
| `[diag.form]` | diagnostics.md | **UNTESTED** |
| `[diag.human]` | diagnostics.md | **UNTESTED** |
| `[diag.json]` | diagnostics.md | json_edits_have_lines_columns_and_a_replacement (tooling.rs; through `render_json`), an_edit_in_a_program_of_modules_names_its_file_and_a_likely_one_says_so (modules.rs; `file`) |
| `[diag.edit]` | diagnostics.md | json_edits_have_lines_columns_and_a_replacement, an_edit_in_a_program_of_modules_names_its_file_and_a_likely_one_says_so (modules.rs; the edit keys `file` and `applicability`) |
| `[diag.edit.ids]` | diagnostics.md | let_mut_fix, rename_fixes_for_names_fields_methods_types_and_functions, ambiguous_did_you_mean_has_no_edit, add_uses_fix_follows_the_call_chain, to_float_fixes, operator_fixes, rename_result_fix, assign_result_fix_for_e032, e102_has_no_edit_because_the_type_is_not_known, w008_a_change_to_a_copy_that_nothing_reads_is_lost (`write-back`), drics_fix_fills_a_hole_only_with_code_e031 (`fill-hole`), fix_turns_bang_into_not (`not-operator`), fix_rewrites_option_patterns_on_a_result (`result-patterns`, `option-patterns`, `parenthesize-not`), and in modules.rs e604_an_import_after_a_declaration_is_moved_up_by_fix (`move-import`), e614_pub_on_a_test_or_main_is_removed_by_fix (`remove-pub`), w600_an_unused_import_is_deleted_by_fix (`remove-import`), e606_only_where_a_local_named_like_an_import_is_used_with_a_dot (`rename-import`), e615_the_full_path_after_an_import_is_fixed (`module-name`), e616_a_module_used_without_an_import_gets_one (`add-import`, `own-module-name`), e610_in_a_test_says_to_declare_the_effect_and_adds_it (`add-uses` for E610) |
| `[diag.prefix]` | diagnostics.md | **UNTESTED** |
| `[diag.phases]` | diagnostics.md | mistakes_example_reports_each_mistake, an_error_in_one_module_stops_the_checks_that_come_after_it (modules.rs; the three steps) |
| `[diag.exit]` | diagnostics.md | drics_run_with_allow_runs_nothing_when_rejected (0, 1 and 2 for `run`), drics_fix_command_dry_run_check_and_write (`check` 0) |
| `[diag.unused-codes]` | diagnostics.md | **UNTESTED** |
| `[diag.w003]` | diagnostics.md | w003_is_retired_because_every_function_value_has_a_type (retired half only) |
| `[enum.decl]` | enums.md | enums_construct_match_and_print, features_example_tests_pass |
| `[enum.decl.empty]` | enums.md | enum_mistakes_are_reported |
| `[enum.decl.names]` | enums.md | **UNTESTED** |
| `[enum.decl.payload]` | enums.md | **UNTESTED** |
| `[enum.variant.global]` | enums.md | enum_mistakes_are_reported (same name in two enums), shadowing_does_not_cover_two_definitions_built_in_types_or_constructors (`enum G { Ok }`), two_modules_may_use_the_same_private_names (modules.rs; per module) |
| `[enum.variant.case]` | enums.md | **UNTESTED** |
| `[enum.ctor]` | enums.md | enums_construct_match_and_print, enum_mistakes_are_reported (E002, R006) |
| `[enum.ctor.fn]` | enums.md | **UNTESTED** |
| `[enum.unit]` | enums.md | enums_construct_match_and_print |
| `[enum.no-struct]` | enums.md | **UNTESTED** |
| `[enum.resolution]` | enums.md | **UNTESTED** |
| `[enum.eq]` | enums.md | e105_bounds_eq_ord_and_key (enum `<` is E105) |
| `[enum.show]` | enums.md | enums_construct_match_and_print |
| `[enum.pattern]` | enums.md | enums_construct_match_and_print, enum_mistakes_are_reported (E024) |
| `[enum.exhaustive]` | enums.md | enum_mistakes_are_reported, features_example_tests_pass, an_irrefutable_tuple_inside_a_variant_covers_it (`Seg((x, _), _)`, `P((1, y))`) |
| `[tool.commands]` | tooling.md | drics_run_with_allow_runs_nothing_when_rejected, drics_fix_command_dry_run_check_and_write |
| `[tool.options]` | tooling.md | **UNTESTED** |
| `[tool.usage-errors]` | tooling.md | cli_diagnostics_have_an_edit_key_and_fix_and_effects_refuse_json (`--json` with `effects` and `fix`), unusable_traces_are_e445 (journal.rs; `run --fakes`, `test --record`), fmt_on_the_command_line (fmt.rs; `fmt --json`), drics_test_compact_prints_only_failures_and_the_totals (tooling.rs; `--compact` with `--verbose`) |
| `[tool.channels]` | tooling.md | drics_run_with_allow_runs_nothing_when_rejected (nothing on stdout, E440 on stderr) |
| `[tool.check]` | tooling.md | drics_fix_command_dry_run_check_and_write (exit 0 after the fix) |
| `[tool.check.json]` | tooling.md | a_hole_has_structured_json_fields (the diagnostics object) |
| `[tool.run]` | tooling.md | drics_run_with_allow_runs_nothing_when_rejected |
| `[tool.test]` | tooling.md | drics_test_props_on_the_command_line (props.rs; `test NAME ... ok`), drics_test_compact_prints_only_failures_and_the_totals, drics_test_prints_only_failures_and_totals_by_default (tooling.rs; the compact default and `--verbose`) |
| `[tool.run.json]` | tooling.md | drics_test_compact_prints_only_failures_and_the_totals (tooling.rs; with `--json`, a progress line per test; the JSON itself is untested) |
| `[tool.allow]` | tooling.md | unknown_grants_are_e444_with_a_suggestion (several values), drics_run_with_allow_runs_nothing_when_rejected |
| `[tool.allow.empty]` | tooling.md | a_run_that_needs_an_ungranted_effect_is_rejected_before_it_starts (`""`), drics_run_with_allow_runs_nothing_when_rejected (no `--allow`) |
| `[tool.allow.errors]` | tooling.md | unknown_grants_are_e444_with_a_suggestion, drics_run_with_allow_runs_nothing_when_rejected (exit 2) |
| `[tool.allow.errors.json]` | tooling.md | cli_diagnostics_have_an_edit_key_and_fix_and_effects_refuse_json |
| `[tool.allow.reject]` | tooling.md | drics_run_with_allow_runs_nothing_when_rejected, the_built_ins_enforce_narrow_grants_at_run_time (one test fails, the other passes) |
| `[tool.capabilities]` | tooling.md | capabilities_name_each_effect_and_its_call_path (the path text, through the library), capabilities_print_a_row_per_module_and_json (modules.rs; the module table) |
| `[tool.capabilities.json]` | tooling.md | drics_run_with_allow_runs_nothing_when_rejected (`"main":{"effects":["Env","Io"]`) |
| `[tool.fix]` | tooling.md | fix_only_one_code_and_never_makes_a_file_worse, drics_fix_command_dry_run_check_and_write, fix_changes_another_modules_pub_signature_only_with_likely (modules.rs; `--likely`) |
| `[tool.fix.rounds]` | tooling.md | add_uses_fix_follows_the_call_chain, the_mistakes_example_is_fixed_as_far_as_is_certain |
| `[tool.fix.helps]` | tooling.md | fix_only_one_code_and_never_makes_a_file_worse |
| `[tool.fix.write]` | tooling.md | drics_fix_command_dry_run_check_and_write (exit 0 and 1, the file written) |
| `[tool.fix.dry-run]` | tooling.md | drics_fix_command_dry_run_check_and_write |
| `[tool.fix.check]` | tooling.md | drics_fix_command_dry_run_check_and_write |
| `[tool.exit]` | tooling.md | drics_run_with_allow_runs_nothing_when_rejected, drics_fix_command_dry_run_check_and_write (partly) |
| `[tool.hole.json]` | tooling.md | a_hole_has_structured_json_fields |
| `[tool.run.record]` | tooling.md | tests/journal.rs: a_trace_is_versioned_and_records_call_args_result_and_effect, replay_and_record_go_through_the_sandbox_like_a_real_run |
| `[tool.test.fakes]` | tooling.md | tests/journal.rs: fakes_answer_the_tests_effects_from_a_recording |
| `[tool.replay]` | tooling.md | tests/journal.rs: replay_reproduces_the_run_without_touching_the_world |
| `[tool.replay.check]` | tooling.md | tests/journal.rs: replay_reproduces_the_run_without_touching_the_world, replay_check_reports_the_first_divergence_as_r016_with_the_call_path |
| `[tool.replay.diff]` | tooling.md | tests/journal.rs: replay_diff_shows_how_the_output_changed |
| `[tool.trace]` | tooling.md | tests/journal.rs: a_trace_is_versioned_and_records_call_args_result_and_effect, a_recorded_trace_names_the_module_of_each_call_and_replays (modules.rs; `module`) |
| `[tool.trace.values]` | tooling.md | tests/journal.rs: trace_values_round_trip_through_json, bigints_and_heaps_have_a_json_form_that_a_trace_refuses (BigInt and Heap) |
| `[tool.trace.print]` | tooling.md | tests/journal.rs: a_trace_is_versioned_and_records_call_args_result_and_effect (`print`) |
| `[tool.trace.errors]` | tooling.md | tests/journal.rs: unusable_traces_are_e445 |
| `[tool.props]` | tooling.md | drics_test_props_on_the_command_line, props_on_a_file_with_no_tests_does_not_say_no_tests (props.rs) |
| `[tool.props.options]` | tooling.md | drics_test_props_on_the_command_line, props_are_deterministic_for_a_seed, ints_are_ordinary_unless_props_extreme (props.rs; `--props=extreme` and its replay command) |
| `[tool.props.report]` | tooling.md | props_find_a_broken_ensures_and_shrink_it (props.rs) |
| `[tool.props.json]` | tooling.md | props_find_a_broken_ensures_and_shrink_it, props_report_overflow_bounds_division_and_callee_preconditions (props.rs; the object, not the command line) |
| `[tool.prove]` | tooling.md | the_command_without_z3_warns_and_plain_check_is_unaffected (prove.rs) |
| `[tool.prove.options]` | tooling.md | the_command_rejects_bad_options, w512_points_at_the_first_clause_and_only_names_a_function (prove.rs; `--only` with no such function) |
| `[tool.prove.output]` | tooling.md | the_command_without_z3_warns_and_plain_check_is_unaffected (prove.rs; the obligation line) |
| `[tool.prove.json]` | tooling.md | the_json_has_the_counterexample_and_a_summary (prove.rs) |
| `[tool.prove.no-solver]` | tooling.md | without_z3_every_clause_stays_a_runtime_check, the_command_without_z3_warns_and_plain_check_is_unaffected, w512_points_at_the_first_clause_and_only_names_a_function (prove.rs; W512's position; W513 untested) |
| `[tool.prove.budget]` | tooling.md | **UNTESTED** |
| `[tool.prove.dump]` | tooling.md | **UNTESTED** |
| `[tool.fmt]` | tooling.md | fmt_on_the_command_line (fmt.rs), fmt_sorts_the_imports_and_writes_pub_first (modules.rs; the imports) |
| `[tool.fmt.check]` | tooling.md | fmt_on_the_command_line (fmt.rs) |
| `[tool.fmt.safe]` | tooling.md | fmt_refuses_a_file_that_does_not_parse, fmt_keeps_the_meaning_of_the_examples_and_programs, fmt_keeps_run_and_test_output (fmt.rs) |
| `[tool.fmt.keep]` | tooling.md | fmt_keeps_every_comment_in_place, fmt_keeps_parentheses_literals_and_shorthand_as_written, fmt_prints_holes, comments_inside_a_parameter_list_are_kept (fmt.rs) |
| `[tool.fmt.style]` | tooling.md | fmt_has_one_style, long_lists_break_one_item_per_line_with_a_trailing_comma, fmt_is_idempotent_on_the_examples_and_programs, the_examples_and_programs_are_already_formatted (fmt.rs) |
| `[tool.engine]` | tooling.md | drics_engine_picks_the_engine, representative_files_give_the_same_results_on_both_engines, run_time_errors_are_the_same_on_both_engines, functions_the_vm_cannot_lower_run_on_the_tree_walker (engines.rs), the_vm_and_the_tree_walker_agree_on_random_programs (vm_fuzz.rs) |
| `[tool.engine.report]` | tooling.md | drics_engine_picks_the_engine (engines.rs; the "lowered" lines only) |
| `[mod.file]` | modules.md | a_diamond_loads_its_shared_module_once |
| `[mod.single]` | modules.md | a_single_file_program_is_loaded_exactly_as_before, one_file_with_a_drics_toml_is_a_program_of_modules |
| `[mod.root]` | modules.md | the_root_is_the_nearest_directory_above_the_entry_with_a_drics_toml |
| `[mod.path]` | modules.md | import_as_and_a_file_beside_a_directory_of_the_same_name, the_root_is_the_nearest_directory_above_the_entry_with_a_drics_toml (`app.cli.main`) |
| `[mod.entry]` | modules.md | e609_a_module_with_main_cannot_be_imported, tests_of_one_module_run_when_it_is_the_entry |
| `[mod.order]` | modules.md | a_diamond_loads_its_shared_module_once, the_three_module_shop_runs_and_its_tests_are_named_by_module (test order) |
| `[mod.import]` | modules.md | e604_an_import_after_a_declaration_is_moved_up_by_fix, importing_an_item_or_writing_from_import_says_how_imports_work (`from`) |
| `[mod.import.name]` | modules.md | e605_two_imports_that_bind_one_name, import_as_and_a_file_beside_a_directory_of_the_same_name |
| `[mod.import.missing]` | modules.md | e600_a_missing_module_with_did_you_mean, importing_an_item_or_writing_from_import_says_how_imports_work |
| `[mod.import.bad-name]` | modules.md | e608_a_file_name_that_is_not_a_module_name |
| `[mod.import.unused]` | modules.md | w600_an_unused_import_is_deleted_by_fix |
| `[mod.qualified]` | modules.md | records_variants_and_fields_cross_modules |
| `[mod.qualified.full]` | modules.md | e615_the_full_path_after_an_import_is_fixed |
| `[mod.qualified.unimported]` | modules.md | e616_a_module_used_without_an_import_gets_one |
| `[mod.resolve]` | modules.md | e601_an_item_the_module_does_not_have |
| `[mod.shadow]` | modules.md | e606_an_import_name_used_for_something_else, e606_only_where_a_local_named_like_an_import_is_used_with_a_dot |
| `[mod.scope]` | modules.md | two_modules_may_use_the_same_private_names |
| `[mod.builtins]` | modules.md | a_module_function_may_shadow_a_built_in_function, e613_a_standard_library_name |
| `[mod.show]` | modules.md | records_variants_and_fields_cross_modules (printed values), call_paths_name_another_modules_function_by_its_module_path |
| `[mod.pub]` | modules.md | e614_pub_on_a_test_or_main_is_removed_by_fix, pub_goes_only_before_fn_type_or_enum, records_variants_and_fields_cross_modules (fields of a `pub type`) |
| `[mod.pub.private-use]` | modules.md | e602_a_private_item_of_another_module |
| `[mod.pub.leak]` | modules.md | e607_a_pub_interface_that_mentions_a_private_item |
| `[mod.cycle]` | modules.md | e603_a_cycle_of_three_and_a_module_that_imports_itself |
| `[mod.check]` | modules.md | an_error_in_one_module_stops_the_checks_that_come_after_it |
| `[mod.effects.contract]` | modules.md | a_generic_pub_fn_and_an_effect_variable_pass_through_a_pure_module, a_call_to_another_module_is_proved_with_its_contracts (prove.rs) |
| `[mod.effects.fix]` | modules.md | fix_changes_another_modules_pub_signature_only_with_likely |
| `[mod.manifest]` | modules.md | e612_what_the_manifest_cannot_say |
| `[mod.budget.which]` | modules.md | the_most_specific_budget_applies |
| `[mod.budget.ceiling]` | modules.md | e611_a_budget_wider_than_the_package |
| `[mod.budget.rule]` | modules.md | e610_covers_uses_function_types_fields_and_literals_but_not_tests, adding_uses_file_in_pricing_is_e610 |
| `[mod.budget.calls]` | modules.md | fix_never_adds_an_effect_past_a_budget |
| `[mod.budget.tests]` | modules.md | e610_in_a_test_says_to_declare_the_effect_and_adds_it, e610_covers_uses_function_types_fields_and_literals_but_not_tests (a test that declares `File`) |
| `[mod.budget.stale]` | modules.md | w601_a_budget_for_no_module |
| `[mod.tools]` | modules.md | the_three_module_shop_runs_and_its_tests_are_named_by_module (run, test, check), a_recorded_trace_names_the_module_of_each_call_and_replays (replay) |
| `[mod.test]` | modules.md | the_three_module_shop_runs_and_its_tests_are_named_by_module, tests_of_one_module_run_when_it_is_the_entry |
| `[mod.capabilities]` | modules.md | capabilities_print_a_row_per_module_and_json |
| `[mod.fix]` | modules.md | an_edit_in_a_program_of_modules_names_its_file_and_a_likely_one_says_so, e604_an_import_after_a_declaration_is_moved_up_by_fix, e616_a_module_used_without_an_import_gets_one |
| `[mod.fmt]` | modules.md | fmt_sorts_the_imports_and_writes_pub_first |
| `[mod.trace]` | modules.md | a_recorded_trace_names_the_module_of_each_call_and_replays, one_file_with_a_drics_toml_is_a_program_of_modules |
| `[mod.contracts]` | modules.md | props_and_holes_see_the_other_modules, a_call_to_another_module_is_proved_with_its_contracts (prove.rs) |

## 10.2 Untested paragraphs

- **lexical.md** (10): `[lex.ident]`, `[lex.keyword]`, `[lex.keyword.not-reserved]`, `[lex.int.range]`, `[lex.float]`, `[lex.bool]`, `[lex.unit]`, `[lex.str.escape]`, `[lex.punct.unknown]`, `[lex.error.first]`
- **types.md** (21): `[types.written]`, `[types.fallback]`, `[types.int]`, `[types.float]`, `[types.bool]`, `[types.str]`, `[types.list]`, `[types.option]`, `[types.result]`, `[types.fn.uses-comma]`, `[types.where-checked]`, `[types.no-generics]`, `[types.record.toplevel]`, `[types.record.no-args]`, `[types.record.redefine]`, `[types.record.nominal]`, `[types.bound.eq.enum]`, `[types.match.scalar]`, `[types.match.list]`, `[types.match.option-result]`, `[types.match.record]`
- **expressions.md** (14): `[expr.type-error]`, `[expr.binary.div-trunc]`, `[expr.binary.float]`, `[expr.binary.concat]`, `[expr.logic]`, `[expr.index.non-list]`, `[expr.method.unknown]`, `[expr.method.receiver]`, `[expr.try.no-convert]`, `[expr.try.ensures]`, `[expr.if.branches]`, `[expr.match.exhaustive.family]`, `[expr.match.nomatch]`, `[expr.struct.check]`
- **statements.md** (11): `[stmt.kinds]`, `[stmt.let.scope]`, `[stmt.assign.unknown]`, `[stmt.assign.root]`, `[stmt.assign.order]`, `[stmt.assign.type]`, `[stmt.assign.value-semantics]`, `[stmt.return.test]`, `[stmt.for.str]`, `[stmt.for.other]`, `[stmt.expect.eq]`
- **functions.md** (17): `[fn.decl.order]`, `[fn.decl.nested]`, `[fn.param]`, `[fn.param.immutable]`, `[fn.param.check]`, `[fn.return.check]`, `[fn.main.params]`, `[fn.main.call]`, `[fn.requires.blame]`, `[fn.ensures.blame]`, `[fn.ensures.return-type]`, `[fn.contract.bool]`, `[fn.contract.errors]`, `[fn.call.order]`, `[fn.value-semantics.callee]`, `[fn.contract.props.hints]`, `[fn.contract.props.meaning]`
- **effects.md** (13): `[effects.labels]`, `[effects.duplicate]`, `[effects.net]`, `[effects.everywhere]`, `[effects.fn-value.join]`, `[effects.lambda.var]`, `[effects.runtime.fn-type]`, `[effects.pending]`, `[effects.sandbox.path.dotdot-link]`, `[effects.sandbox.guarantee]`, `[effects.sandbox.limits]`, `[effects.journal.secrets]`, `[effects.journal.limits]`
- **builtins.md** (15): `[builtins.fn.read_file]`, `[builtins.fn.write_file]`, `[builtins.fn.now_ms]`, `[builtins.fn.env_var]`, `[builtins.fn.not-values]`, `[builtins.method]`, `[builtins.method.to_str]`, `[builtins.method.to_float]`, `[builtins.method.abs]`, `[builtins.method.trim]`, `[builtins.method.contains]`, `[builtins.method.split]`, `[builtins.method.first-last]`, `[builtins.method.reverse]`, `[builtins.method.fn-args]`
- **tests.md** (7): `[test.unique]`, `[test.body]`, `[test.return]`, `[test.try]`, `[test.isolation]`, `[test.output]`, `[test.in-file]`
- **diagnostics.md** (4): `[diag.form]`, `[diag.human]`, `[diag.prefix]`, `[diag.unused-codes]`
- **enums.md** (6): `[enum.decl.names]`, `[enum.decl.payload]`, `[enum.variant.case]`, `[enum.ctor.fn]`, `[enum.no-struct]`, `[enum.resolution]`
- **tooling.md** (3): `[tool.options]`, `[tool.prove.budget]`, `[tool.prove.dump]`

Every paragraph of modules.md is covered.

## 10.3 Suggested next tests

The highest-value gaps, because they pin down behavior a second implementation could easily get
wrong, or behavior listed in the errata:

1. `[tool.prove.no-solver]`: W513 and its position, with a fake solver that prints something that is
   not an answer.
2. `[fn.contract.props.hints]`: that a bounded parameter is generated inside its bounds and at them,
   and that every kept tuple satisfies `requires`.
3. `[effects.journal.complete]`: record and replay every effectful built-in (`eprint`, `write_file`,
   `env_var` of an unset key, a failed `read_file`) and compare the replayed output and exit status.
4. `[tool.prove.budget]` and `[tool.prove.dump]`: the 30-second file budget and `DRICS_PROVE_DUMP`.
5. `[tool.run.json]`, `[tool.options]`: the JSON of `run` and `test` end to end, `--allow=...` and
   `--code=...`, and a value-taking option at the end of the command line.
6. `[effects.sandbox.path.dotdot-link]` is now covered (`a_link_followed_by_dot_dot_cannot_escape_a_file_grant`);
   `[effects.sandbox.guarantee]` and `[effects.sandbox.limits]` still need end-to-end tests.
7. `[lex.whitespace.continuation]`: a line starting with `+`, `?` (with a space) or `and` continues
   the previous line, while `-`, `(`, `[` and `?name` do not.
8. `[stmt.assign.order]`: index order in `m[i][j] = v` (the mutating-method half, errata E8, is
   covered since 0.8.1).
9. `[types.bound.eq.enum]`: `==` on an enum with a function payload, which is E105 since 0.9.8
   (the December 23, 2026 rule, 2A; `an_enum_holding_a_function_is_not_eq` covers it).
10. `[enum.variant.case]`: a lowercase variant name in a pattern (errata E25).
11. `[stmt.assign.type]` and `[stmt.assign.declared]`: element, map entry and Unit-place assignment
    (errata E7, E28).
12. `[fn.return.none]`: a function with no return type discards its body's value (errata E4).
13. `[expr.match.exhaustive.family]` and `[expr.match.nomatch]`: pattern-based exhaustiveness and R007.
14. Every diagnostic code with no test: L001 to L006, L008, P001, P003 to P005, P007, P008, E011 (only
    one form tested), E012 (only one form), E013, E015 to E018, W002, R000, R007, R010, R011.
15. `[mod.budget.tests]` and `[mod.effects.fix]`: once Hardik decides errata E52 and E53, a test that a
    test's `uses` is limited by the package's `effects`, and that an E003 in a test of a module is a
    certain edit, not a `likely` one.
16. `[lex.keyword]` and `[lex.keyword.not-reserved]`: `import` and `pub` as names are errors, and `as`,
    `loop` and `const` are ordinary names.
17. `[tool.engine.report]`: the "runs on the tree-walker" lines, with an unchecked program the VM does
    not lower.
