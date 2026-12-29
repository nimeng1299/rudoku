// HoDoKu's displayed intermediate boards, not the original puzzles. None of
// these three positions requires additional prior candidate eliminations.
// https://hodoku.sourceforge.net/en/show_example.php?file=lc201&tech=Locked+Candidates+Type+2+%28Claiming%29
pub const CLAIMING: &str =
    "318005406000603810006080503864952137123476958795318264030500780000007305000039641";
// https://hodoku.sourceforge.net/en/show_example.php?file=n201&tech=Naked+Pair
pub const NAKED_PAIR: &str =
    "700849030928135006400267089642783951397451628815692300204516093100008060500004010";
// https://hodoku.sourceforge.net/en/show_example.php?file=h201&tech=Hidden+Pair
pub const HIDDEN_PAIR: &str =
    "049132000081479000327685914096051800075028000038046005853267000712894563964513000";

// Reduced from the completed grid in tests/model.rs and NAKED_PAIR respectively.
// The first seven techniques stall on the literal boards. No prior exclusions.
pub const NAKED_TRIPLE: &str =
    "534678912072195300000342500059061423420053001013024850000507200280409005005286100";
pub const HIDDEN_TRIPLE: &str =
    "000809030908130006400200089642783951397451628815692300004506093000008060000000010";
