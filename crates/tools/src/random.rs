use std::fs::File;
use std::io::{self, Read};

/// So many random bytes from the system, as text: two letters or digits for each.
pub fn random(bytes: usize) -> io::Result<String> {
    let mut random = vec![0; bytes];
    File::open("/dev/urandom")?.read_exact(&mut random)?;
    Ok(random.iter().map(|byte| format!("{byte:02x}")).collect())
}
