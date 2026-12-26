//! The desktop's own file dialog for a mod: `ClientHost::choose_file`, answered by `file_chosen`.

/// What `ClientHost::choose_file` asks the player.
// exhaustive: a mod builds it with a literal
#[derive(Clone, Debug, Default, PartialEq, Eq, horizon_mod_api_macros::Wire)]
pub struct FileChoice {
    /// A number of your own, given back in `file_chosen`.
    pub request: u32,
    /// The dialog's title.
    pub title: String,
    /// The folder it opens in, inside the game's, made when missing: plain names with `/` between
    /// them (`books`). Empty for the game's own.
    pub folder: String,
    /// The file name it offers to save under. Empty for none.
    pub name: String,
    /// The endings it lists, without their dot (`json`); a name typed without one gets the first.
    /// Every file when empty.
    pub endings: Vec<String>,
    /// What to write into the file the player names. None asks for a file that exists, to read.
    pub save: Option<Vec<u8>>,
}
