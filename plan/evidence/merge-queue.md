# What GitHub's merge queue does

Tried on 25 December 2026 with changes made for it, for [#998](https://github.com/dawai-app/dawai/issues/998). GitHub's own pages don't say all of this.

- This page is itself the first change that went in through the queue.
- **Nothing can be pushed to a branch in the queue,** not while it's tested and not while it waits. GitHub refuses it with "protected branch hook declined", and the test goes on with the commit that was read.
