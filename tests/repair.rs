use plato_ternary_bridge::compression::TernaryCompression;
use plato_ternary_bridge::fleet_vote::FleetVote;
use plato_ternary_bridge::room_state::TernaryRoomState;
use plato_ternary_bridge::threshold::{to_trit, TernaryThreshold};
use std::panic::catch_unwind;

#[test]
fn a_missing_reading_is_not_normal() {
    for t in [
        TernaryThreshold::range(0.0, 10.0),
        TernaryThreshold::single(1.0),
        TernaryThreshold::dead_zone(2.0, 8.0, 1.0, 9.0, None),
    ] {
        let got = format!("{:?}", to_trit(f64::NAN, &t));
        assert!(got.starts_with("Err"), "{got}");
    }
    let got = format!("{:?}", to_trit(5.0, &TernaryThreshold::range(10.0, 0.0)));
    assert!(got.starts_with("Err"), "{got}");
}

#[test]
fn bad_votes_do_not_panic() {
    for v in [2i8, -2, 127] {
        assert!(catch_unwind(|| format!("{:?}", FleetVote::majority(&[v], 1))).is_ok());
        assert!(catch_unwind(|| format!("{:?}", FleetVote::consensus(&[v], 1))).is_ok());
    }
}

#[test]
fn no_votes_meet_no_quorum() {
    let got = format!("{:?}", FleetVote::majority(&[], 0));
    assert!(got.contains("quorum_met: false"), "{got}");
}

#[test]
fn histories_of_changing_size_are_refused() {
    let state = |v: Vec<i8>| {
        let json = v;
        #[allow(clippy::redundant_closure_call)]
        TernaryRoomState::new(json).unwrap()
    };
    let history = [state(vec![1, 0, 0]), state(vec![1, 0, 0, 1])];
    let history: Vec<TernaryRoomState> = history.into_iter().collect();
    let got = catch_unwind(|| format!("{:?}", TernaryCompression::delta_encode(&history)));
    assert!(got.is_ok_and(|g| g.starts_with("Err")));
}
