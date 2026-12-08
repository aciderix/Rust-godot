//! Port of `core/error/error_list.h` + `core/error/error_list.cpp`.
//!
//! Generic error list returned throughout the engine. Values are part of the
//! public ABI (GDScript `@GlobalScope` constants, GDExtension, Android `Error.kt`):
//! they must never be reordered.
// @godot-unit: core/error/error_list

use crate::ttrc;

/// `enum Error` — variant names follow ADR-0005 (mechanical UpperCamelCase of the C++ enumerator).
// @godot-symbol: Error
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Error {
    // @godot-symbol: Error::OK
    Ok = 0,
    // @godot-symbol: Error::FAILED
    Failed = 1,
    // @godot-symbol: Error::ERR_UNAVAILABLE
    ErrUnavailable = 2,
    // @godot-symbol: Error::ERR_UNCONFIGURED
    ErrUnconfigured = 3,
    // @godot-symbol: Error::ERR_UNAUTHORIZED
    ErrUnauthorized = 4,
    // @godot-symbol: Error::ERR_PARAMETER_RANGE_ERROR
    ErrParameterRangeError = 5,
    // @godot-symbol: Error::ERR_OUT_OF_MEMORY
    ErrOutOfMemory = 6,
    // @godot-symbol: Error::ERR_FILE_NOT_FOUND
    ErrFileNotFound = 7,
    // @godot-symbol: Error::ERR_FILE_BAD_DRIVE
    ErrFileBadDrive = 8,
    // @godot-symbol: Error::ERR_FILE_BAD_PATH
    ErrFileBadPath = 9,
    // @godot-symbol: Error::ERR_FILE_NO_PERMISSION
    ErrFileNoPermission = 10,
    // @godot-symbol: Error::ERR_FILE_ALREADY_IN_USE
    ErrFileAlreadyInUse = 11,
    // @godot-symbol: Error::ERR_FILE_CANT_OPEN
    ErrFileCantOpen = 12,
    // @godot-symbol: Error::ERR_FILE_CANT_WRITE
    ErrFileCantWrite = 13,
    // @godot-symbol: Error::ERR_FILE_CANT_READ
    ErrFileCantRead = 14,
    // @godot-symbol: Error::ERR_FILE_UNRECOGNIZED
    ErrFileUnrecognized = 15,
    // @godot-symbol: Error::ERR_FILE_CORRUPT
    ErrFileCorrupt = 16,
    // @godot-symbol: Error::ERR_FILE_MISSING_DEPENDENCIES
    ErrFileMissingDependencies = 17,
    // @godot-symbol: Error::ERR_FILE_EOF
    ErrFileEof = 18,
    // @godot-symbol: Error::ERR_CANT_OPEN
    ErrCantOpen = 19,
    // @godot-symbol: Error::ERR_CANT_CREATE
    ErrCantCreate = 20,
    // @godot-symbol: Error::ERR_QUERY_FAILED
    ErrQueryFailed = 21,
    // @godot-symbol: Error::ERR_ALREADY_IN_USE
    ErrAlreadyInUse = 22,
    // @godot-symbol: Error::ERR_LOCKED
    ErrLocked = 23,
    // @godot-symbol: Error::ERR_TIMEOUT
    ErrTimeout = 24,
    // @godot-symbol: Error::ERR_CANT_CONNECT
    ErrCantConnect = 25,
    // @godot-symbol: Error::ERR_CANT_RESOLVE
    ErrCantResolve = 26,
    // @godot-symbol: Error::ERR_CONNECTION_ERROR
    ErrConnectionError = 27,
    // @godot-symbol: Error::ERR_CANT_ACQUIRE_RESOURCE
    ErrCantAcquireResource = 28,
    // @godot-symbol: Error::ERR_CANT_FORK
    ErrCantFork = 29,
    // @godot-symbol: Error::ERR_INVALID_DATA
    ErrInvalidData = 30,
    // @godot-symbol: Error::ERR_INVALID_PARAMETER
    ErrInvalidParameter = 31,
    // @godot-symbol: Error::ERR_ALREADY_EXISTS
    ErrAlreadyExists = 32,
    // @godot-symbol: Error::ERR_DOES_NOT_EXIST
    ErrDoesNotExist = 33,
    // @godot-symbol: Error::ERR_DATABASE_CANT_READ
    ErrDatabaseCantRead = 34,
    // @godot-symbol: Error::ERR_DATABASE_CANT_WRITE
    ErrDatabaseCantWrite = 35,
    // @godot-symbol: Error::ERR_COMPILATION_FAILED
    ErrCompilationFailed = 36,
    // @godot-symbol: Error::ERR_METHOD_NOT_FOUND
    ErrMethodNotFound = 37,
    // @godot-symbol: Error::ERR_LINK_FAILED
    ErrLinkFailed = 38,
    // @godot-symbol: Error::ERR_SCRIPT_FAILED
    ErrScriptFailed = 39,
    // @godot-symbol: Error::ERR_CYCLIC_LINK
    ErrCyclicLink = 40,
    // @godot-symbol: Error::ERR_INVALID_DECLARATION
    ErrInvalidDeclaration = 41,
    // @godot-symbol: Error::ERR_DUPLICATE_SYMBOL
    ErrDuplicateSymbol = 42,
    // @godot-symbol: Error::ERR_PARSE_ERROR
    ErrParseError = 43,
    // @godot-symbol: Error::ERR_BUSY
    ErrBusy = 44,
    // @godot-symbol: Error::ERR_SKIP
    ErrSkip = 45,
    // @godot-symbol: Error::ERR_HELP
    ErrHelp = 46,
    // @godot-symbol: Error::ERR_BUG
    ErrBug = 47,
    // @godot-symbol: Error::ERR_PRINTER_ON_FIRE
    ErrPrinterOnFire = 48,
    // @godot-symbol: Error::ERR_MAX
    ErrMax = 49,
}

impl Error {
    /// Number of real error codes (`ERR_MAX`).
    pub const COUNT: usize = Error::ErrMax as usize;

    /// Every variant in declaration order (index == value).
    pub const ALL: [Error; Error::COUNT + 1] = [
        Error::Ok,
        Error::Failed,
        Error::ErrUnavailable,
        Error::ErrUnconfigured,
        Error::ErrUnauthorized,
        Error::ErrParameterRangeError,
        Error::ErrOutOfMemory,
        Error::ErrFileNotFound,
        Error::ErrFileBadDrive,
        Error::ErrFileBadPath,
        Error::ErrFileNoPermission,
        Error::ErrFileAlreadyInUse,
        Error::ErrFileCantOpen,
        Error::ErrFileCantWrite,
        Error::ErrFileCantRead,
        Error::ErrFileUnrecognized,
        Error::ErrFileCorrupt,
        Error::ErrFileMissingDependencies,
        Error::ErrFileEof,
        Error::ErrCantOpen,
        Error::ErrCantCreate,
        Error::ErrQueryFailed,
        Error::ErrAlreadyInUse,
        Error::ErrLocked,
        Error::ErrTimeout,
        Error::ErrCantConnect,
        Error::ErrCantResolve,
        Error::ErrConnectionError,
        Error::ErrCantAcquireResource,
        Error::ErrCantFork,
        Error::ErrInvalidData,
        Error::ErrInvalidParameter,
        Error::ErrAlreadyExists,
        Error::ErrDoesNotExist,
        Error::ErrDatabaseCantRead,
        Error::ErrDatabaseCantWrite,
        Error::ErrCompilationFailed,
        Error::ErrMethodNotFound,
        Error::ErrLinkFailed,
        Error::ErrScriptFailed,
        Error::ErrCyclicLink,
        Error::ErrInvalidDeclaration,
        Error::ErrDuplicateSymbol,
        Error::ErrParseError,
        Error::ErrBusy,
        Error::ErrSkip,
        Error::ErrHelp,
        Error::ErrBug,
        Error::ErrPrinterOnFire,
        Error::ErrMax,
    ];

    /// C++ freely converts integers to `Error`; this is the checked equivalent.
    /// Returns `None` for values outside `0..=ERR_MAX`.
    pub const fn from_i32(v: i32) -> Option<Error> {
        if v >= 0 && (v as usize) <= Error::COUNT {
            Some(Error::ALL[v as usize])
        } else {
            None
        }
    }

    /// Description from `error_names[]` (`None` for `ERR_MAX`, which has no entry).
    pub fn name(self) -> Option<&'static str> {
        ERROR_NAMES.get(self as usize).copied()
    }
}

/// `const char *error_names[]` — one translatable description per error code
/// (`static_assert(std_size(error_names) == ERR_MAX)` is enforced by the array type).
// @godot-symbol: error_names
pub static ERROR_NAMES: [&str; Error::COUNT] = [
    ttrc!("OK"),                            // OK
    ttrc!("Failed"),                        // FAILED
    ttrc!("Unavailable"),                   // ERR_UNAVAILABLE
    ttrc!("Unconfigured"),                  // ERR_UNCONFIGURED
    ttrc!("Unauthorized"),                  // ERR_UNAUTHORIZED
    ttrc!("Parameter out of range"),        // ERR_PARAMETER_RANGE_ERROR
    ttrc!("Out of memory"),                 // ERR_OUT_OF_MEMORY
    ttrc!("File not found"),                // ERR_FILE_NOT_FOUND
    ttrc!("File: Bad drive"),               // ERR_FILE_BAD_DRIVE
    ttrc!("File: Bad path"),                // ERR_FILE_BAD_PATH
    ttrc!("File: Permission denied"),       // ERR_FILE_NO_PERMISSION
    ttrc!("File already in use"),           // ERR_FILE_ALREADY_IN_USE
    ttrc!("Can't open file"),               // ERR_FILE_CANT_OPEN
    ttrc!("Can't write file"),              // ERR_FILE_CANT_WRITE
    ttrc!("Can't read file"),               // ERR_FILE_CANT_READ
    ttrc!("File unrecognized"),             // ERR_FILE_UNRECOGNIZED
    ttrc!("File corrupt"),                  // ERR_FILE_CORRUPT
    ttrc!("Missing dependencies for file"), // ERR_FILE_MISSING_DEPENDENCIES
    ttrc!("End of file"),                   // ERR_FILE_EOF
    ttrc!("Can't open"),                    // ERR_CANT_OPEN
    ttrc!("Can't create"),                  // ERR_CANT_CREATE
    ttrc!("Query failed"),                  // ERR_QUERY_FAILED
    ttrc!("Already in use"),                // ERR_ALREADY_IN_USE
    ttrc!("Locked"),                        // ERR_LOCKED
    ttrc!("Timeout"),                       // ERR_TIMEOUT
    ttrc!("Can't connect"),                 // ERR_CANT_CONNECT
    ttrc!("Can't resolve"),                 // ERR_CANT_RESOLVE
    ttrc!("Connection error"),              // ERR_CONNECTION_ERROR
    ttrc!("Can't acquire resource"),        // ERR_CANT_ACQUIRE_RESOURCE
    ttrc!("Can't fork"),                    // ERR_CANT_FORK
    ttrc!("Invalid data"),                  // ERR_INVALID_DATA
    ttrc!("Invalid parameter"),             // ERR_INVALID_PARAMETER
    ttrc!("Already exists"),                // ERR_ALREADY_EXISTS
    ttrc!("Does not exist"),                // ERR_DOES_NOT_EXIST
    ttrc!("Can't read database"),           // ERR_DATABASE_CANT_READ
    ttrc!("Can't write database"),          // ERR_DATABASE_CANT_WRITE
    ttrc!("Compilation failed"),            // ERR_COMPILATION_FAILED
    ttrc!("Method not found"),              // ERR_METHOD_NOT_FOUND
    ttrc!("Link failed"),                   // ERR_LINK_FAILED
    ttrc!("Script failed"),                 // ERR_SCRIPT_FAILED
    ttrc!("Cyclic link detected"),          // ERR_CYCLIC_LINK
    ttrc!("Invalid declaration"),           // ERR_INVALID_DECLARATION
    ttrc!("Duplicate symbol"),              // ERR_DUPLICATE_SYMBOL
    ttrc!("Parse error"),                   // ERR_PARSE_ERROR
    ttrc!("Busy"),                          // ERR_BUSY
    ttrc!("Skip"),                          // ERR_SKIP
    ttrc!("Help"),                          // ERR_HELP
    ttrc!("Bug"),                           // ERR_BUG
    ttrc!("Printer on fire"),               // ERR_PRINTER_ON_FIRE
];
