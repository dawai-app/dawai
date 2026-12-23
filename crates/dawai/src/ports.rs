//! The ports dawai answers on. Only this Mac can reach them.

use std::io::ErrorKind;
use std::net::{Ipv4Addr, SocketAddrV4, TcpListener, TcpStream};
use std::time::Duration;

/// Another app on the owner's Mac uses these.
const NOT_OURS: [u16; 2] = [8787, 4173];

/// Something on this Mac answers at once, or isn't there.
const ANSWERS_WITHIN: Duration = Duration::from_secs(1);

pub fn allowed(port: u16) -> Result<(), String> {
    if NOT_OURS.contains(&port) {
        return Err(format!(
            "port {port} belongs to another app on this Mac. Give another, or 0 for any free one."
        ));
    }
    Ok(())
}

/// Port 0 means any free one. One that's taken is refused, with what to do first, for whoever
/// calls this to go on from: whoever asked for the port is going to look there.
pub fn open(port: u16) -> Result<TcpListener, String> {
    allowed(port)?;
    if port == 0 {
        return any_free(|port| allowed(port).is_ok());
    }
    let taken = || format!("port {port} is taken by another program. Quit that program");
    let at = SocketAddrV4::new(Ipv4Addr::LOCALHOST, port);
    if somebody_answers(at) {
        return Err(taken());
    }
    TcpListener::bind(at).map_err(|e| match e.kind() {
        ErrorKind::AddrInUse => taken(),
        _ => format!("port {port} couldn't be opened: {e}. Put that right"),
    })
}

/// The system picks. One it shouldn't have picked is held until there's a right one, so it isn't picked again.
fn any_free(right: impl Fn(u16) -> bool) -> Result<TcpListener, String> {
    let mut wrong = vec![];
    loop {
        let got = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .map_err(|e| format!("no free port could be opened: {e}"))?;
        if right(number(&got)?) {
            return Ok(got);
        }
        wrong.push(got);
    }
}

/// A Mac lets us open a port for this Mac alone while another program has it for the whole network, and would then send
/// us what was meant for that one. So opening it isn't enough to know that it's free.
fn somebody_answers(at: SocketAddrV4) -> bool {
    match TcpStream::connect_timeout(&at.into(), ANSWERS_WITHIN) {
        // The system may pick this very port for our end, and then we've reached ourselves.
        Ok(stream) => stream.local_addr().ok() != Some(at.into()),
        Err(e) => e.kind() == ErrorKind::TimedOut,
    }
}

pub fn number(listener: &TcpListener) -> Result<u16, String> {
    match listener.local_addr() {
        Ok(at) => Ok(at.port()),
        Err(e) => Err(format!("it couldn't tell which port it got: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// About half of what the system picks is wrong here, so twenty right ones in a row aren't luck.
    #[test]
    fn a_free_port_is_never_one_that_isnt_allowed() {
        for _ in 0..20 {
            let got = any_free(|port| port % 4 > 1).expect("a port");
            assert!(number(&got).expect("its number") % 4 > 1);
        }
    }
}
