use super::*;

#[test]
fn hex_cuts_the_zero_padding() {
    assert_eq!(hex(&[1, 0, 2, 0, 0]), "01 00 02 (+2 zero bytes)");
    assert_eq!(hex(&[0, 0]), "00 (+1 zero bytes)");
    assert_eq!(hex(&[1, 2]), "01 02");
}
