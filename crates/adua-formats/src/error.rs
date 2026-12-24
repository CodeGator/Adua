//! Why a song couldn't be read or written, in a form a caller can act on: a file that isn't
//! there is not a file that is damaged, and neither is one that is too large. Every variant
//! says what went wrong in words (`Display`), as the messages always did.

use crate::limits::TooLarge;
use std::fmt;
use std::io;

/// What went wrong reading or writing a song.
#[derive(Debug)]
pub enum FormatError {
    /// The file couldn't be read or written at all: not there, no permission, the disk full.
    Io(io::Error),
    /// A kind of file, or a version or layout of one, that Adua doesn't read or write.
    Unsupported(String),
    /// What the file holds isn't what its kind should hold, or has been damaged.
    Damaged(String),
    /// The file asks for more than Adua will read, or the song for more than a format can hold.
    TooLarge(String),
    /// A well-formed file with nothing in it Adua can use (no notes, no tracks it can show).
    Empty(String),
}

impl FormatError {
    /// Whether the file isn't there.
    pub fn is_missing(&self) -> bool {
        matches!(self, FormatError::Io(e) if e.kind() == io::ErrorKind::NotFound)
    }

    /// Whether the file is at fault, as opposed to the program's access to it: there is
    /// no use trying it again.
    pub fn is_the_files_fault(&self) -> bool {
        !matches!(self, FormatError::Io(_))
    }
}

impl fmt::Display for FormatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FormatError::Io(e) => e.fmt(f),
            FormatError::Unsupported(m)
            | FormatError::Damaged(m)
            | FormatError::TooLarge(m)
            | FormatError::Empty(m) => f.write_str(m),
        }
    }
}

impl std::error::Error for FormatError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            FormatError::Io(e) => Some(e),
            _ => None,
        }
    }
}

impl From<io::Error> for FormatError {
    fn from(e: io::Error) -> FormatError {
        match e.kind() {
            io::ErrorKind::FileTooLarge => FormatError::TooLarge(e.to_string()),
            // What a reader says of bytes that can't be what they should be.
            io::ErrorKind::InvalidData | io::ErrorKind::UnexpectedEof => {
                FormatError::Damaged(e.to_string())
            }
            _ => FormatError::Io(e),
        }
    }
}

impl From<zip::result::ZipError> for FormatError {
    fn from(e: zip::result::ZipError) -> FormatError {
        match e {
            zip::result::ZipError::Io(e) => e.into(),
            other => FormatError::Damaged(other.to_string()),
        }
    }
}

impl From<TooLarge> for FormatError {
    fn from(e: TooLarge) -> FormatError {
        FormatError::TooLarge(e.to_string())
    }
}

/// A message on its own is a file that isn't right: the usual reason for one.
impl From<String> for FormatError {
    fn from(m: String) -> FormatError {
        FormatError::Damaged(m)
    }
}

impl From<&str> for FormatError {
    fn from(m: &str) -> FormatError {
        FormatError::Damaged(m.to_string())
    }
}

/// For the parts of the app that still carry errors as words.
impl From<FormatError> for String {
    fn from(e: FormatError) -> String {
        e.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_say_what_kind_of_trouble_it_is() {
        let missing = FormatError::from(io::Error::from(io::ErrorKind::NotFound));
        assert!(missing.is_missing() && !missing.is_the_files_fault());
        assert!(
            std::error::Error::source(&missing).is_some(),
            "the cause is kept"
        );
        let big = FormatError::from(io::Error::new(
            io::ErrorKind::FileTooLarge,
            TooLarge::UNPACKED,
        ));
        assert!(
            matches!(&big, FormatError::TooLarge(m) if m.contains("too large")),
            "{big}"
        );
        assert!(matches!(
            FormatError::from(io::Error::from(io::ErrorKind::InvalidData)),
            FormatError::Damaged(_)
        ));
        assert!(matches!(
            FormatError::from("it ended early"),
            FormatError::Damaged(_)
        ));
        assert_eq!(
            FormatError::Empty("No notes.".into()).to_string(),
            "No notes."
        );
        assert_eq!(
            String::from(FormatError::Unsupported("Not here.".into())),
            "Not here."
        );
    }
}
