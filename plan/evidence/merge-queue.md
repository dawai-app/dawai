# What GitHub's merge queue does

Tried on 25 December 2026 with changes made for it, for [#998](https://github.com/dawai-app/dawai/issues/998). GitHub's own pages don't say all of this.

- This page is itself the first change that went in through the queue.
- **It takes 11 to 12 minutes a change.** #1013 went in at 01:00:33 UTC and was in main at 01:12:14. Main is then exactly the commit that was tested, and its message is the pull request's title and description.
