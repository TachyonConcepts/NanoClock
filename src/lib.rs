//! Unix time to calendar date and HTTP `Date` header, as fast as I could make it.
//!
//! ```
//! use nano_clock::{DateTime, HttpDate};
//!
//! let dt = DateTime::from_unix(784_111_777);
//! assert_eq!((dt.year, dt.month, dt.day), (1994, 11, 6));
//!
//! let mut date = HttpDate::at(784_111_777);
//! assert_eq!(date.as_bytes(), b"Sun, 06 Nov 1994 08:49:37 GMT");
//!
//! // In a server loop: the text is rebuilt only when the second changes.
//! date.update();
//! let header: &[u8; 37] = date.header(); // b"Date: ... GMT\r\n"
//! # let _ = header;
//! ```
//!
//! No allocations. The only dependency is `libc`, on Unix, for the clock calls.

#![deny(unsafe_code)]
#![warn(missing_docs)]

mod clock;
mod date;
mod http;

pub use clock::{monotonic_nanos, unix_time};
pub use date::DateTime;
pub use http::{HTTP_DATE_LEN, HttpDate, write_http_date};
