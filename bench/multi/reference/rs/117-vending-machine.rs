#[derive(Debug, Clone, PartialEq)]
struct VmEvent {
    kind: String,
    amount: i64,
}

#[derive(Debug, Clone, PartialEq)]
struct Vending {
    state: VmState,
    credit: i64,
    stock: i64,
    returned: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum VmState {
    Idle,
    Collecting,
    SoldOut,
}

fn run_vending(price: i64, stock: i64, events: &[VmEvent]) -> Result<Vending, String> {
    let start = if stock == 0 { VmState::SoldOut } else { VmState::Idle };
    let mut m = Vending { state: start, credit: 0, stock, returned: 0 };
    for (n, e) in events.iter().enumerate() {
        match e.kind.as_str() {
            "coin" => {
                if ![5, 10, 25].contains(&e.amount) {
                    return Err(format!("bad coin at {}", n));
                }
                if m.state == VmState::SoldOut {
                    m.returned += e.amount;
                } else {
                    m.credit += e.amount;
                    m.state = VmState::Collecting;
                }
            }
            "buy" => {
                if m.state == VmState::Collecting && m.credit >= price {
                    m.stock -= 1;
                    m.returned += m.credit - price;
                    m.credit = 0;
                    m.state = if m.stock == 0 { VmState::SoldOut } else { VmState::Idle };
                }
            }
            "refund" => {
                m.returned += m.credit;
                m.credit = 0;
                if m.state == VmState::Collecting {
                    m.state = VmState::Idle;
                }
            }
            "restock" => {
                if e.amount < 1 {
                    return Err(format!("bad restock at {}", n));
                }
                m.stock += e.amount;
                if m.state == VmState::SoldOut {
                    m.state = VmState::Idle;
                }
            }
            _ => return Err(format!("unknown event at {}", n)),
        }
    }
    Ok(m)
}
