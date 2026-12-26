# Changelog

## 0.2.0

- Breaking: unusable input is now an error instead of a panic or a "normal" trit. `to_trit`, `TernaryRoomState::new`/`from_sensors`/`unpack`, `RoomVote::new`/`with_weight`, the vote functions and the encode/decode functions return `Result`; `hamming_distance` and `dot_product` return `Option`.
- A NaN reading is no longer reported as normal.
- No votes never meet a quorum. A room with no sensors displays `NO SENSORS`, not `OK`.
- Delta encoding refuses states of different lengths instead of dropping trits. `rle_decode` is limited to 1,000,000 states.
- Documentation examples compile. The LICENSE file and CONTRIBUTING say MIT, matching Cargo.toml.
