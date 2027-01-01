//! A `play` right after dawai has opened, while its sound device is still being opened. It waits a little for that, without the
//! song, so nobody else does.
use crate::{Call, GoesOn, Refusal, StillOpens};
use serde_json::Value;
use std::thread::sleep;
use std::time::{Duration, Instant};

/// How long it waits at most. After that the cue is refused, and the agent is told to try again.
pub(super) const MOST: Duration = Duration::from_secs(3);
/// How often it looks.
const LOOKS: Duration = Duration::from_millis(20);

/// What a call has to wait for, if it says `play` and the device is still being opened.
pub(super) fn before(call: &Call) -> Option<StillOpens> {
    let all = call.fields.get("do").and_then(Value::as_array)?;
    let plays = all.iter().any(|one| one.get("play").is_some());
    call.dawai.still_opens().filter(|_| plays)
}

/// Waits until it's open or couldn't be, for so long at most. Which of these it is, the song says.
pub(super) fn waits(opens: &StillOpens, most: Duration, goes_on: GoesOn) -> Result<(), Refusal> {
    let until = Instant::now() + most;
    while opens() && Instant::now() < until {
        goes_on()?;
        sleep(LOOKS);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_doesnt_wait_for_ever_or_for_nobody() {
        let never: StillOpens = Box::new(|| true);
        assert!(waits(&never, LOOKS, &|| Ok(())).is_ok());
        let gone = || -> Result<(), Refusal> {
            Err(Refusal::new(
                "Nobody is there any more",
                "Call `look` again",
            ))
        };
        assert!(waits(&never, MOST, &gone).is_err());
    }
}
