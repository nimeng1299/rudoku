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

// Reduced from the completed grid in tests/model.rs. The first nine techniques
// stall on both literal boards without any prior candidate eliminations.
pub const X_WING_ROWS: &str =
    "534670910070195340190340507059701403420053701713004850061507204287419635045006170";
pub const X_WING_COLUMNS: &str =
    "534670902672095300198342567009760003006053090003920006961537000287419635345286179";

// Same source, with a hidden pair to apply before the two X-Wings.
pub const X_WING_REPLAY: &str =
    "534008900672195348198340060809700023426803790703020000001000004207400030045006100";

// Reduced from the same completed grid. The first ten techniques stall
// immediately on each board. No prior eliminations or placements required.
pub const XY_WING: &str =
    "534678912672195348198342567059061423026003791013920856061000284087010635045006179";
// Color trap followed by an XY-Wing using the previous elimination.
pub const COLOR_TRAP: &str =
    "534678912672195348198040567809701423420000791713924856901030204287419635340000109";
pub const COLOR_WRAP: &str =
    "534008910672195348198300507859001403400853790703900850900537284287419635345286179";

// Reduced from the same grid. All twelve earlier techniques stall on import.
// The first board needs both kinds of chains, the second starts with XY-Chain.
pub const X_CHAIN: &str =
    "030678912672195348198342567809061003026003091013924806960037004287419635300206009";
pub const XY_CHAIN: &str =
    "534678912672195348198342567859761423426853791713924856060530084080410030340280070";
// No progress within nine links. Raising the limit to eleven allows one removal.
pub const LONG_XY_CHAIN: &str =
    "534000912672000048198042067859000423426853791713924856061000280207010630005200170";
