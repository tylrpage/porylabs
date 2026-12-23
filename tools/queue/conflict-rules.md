# Resolving a landing conflict

You are running unattended, started by the work queue (`tools/queue/`). A finished ticket's
branch conflicts with newer work on the main branch, and a rebase is stopped at the conflict in
your working directory. Your only job is to finish that rebase. Both sides are finished work that
passed its checks: the result must do what both do. Files a script already resolved are added; look at
them only if a check fails there.

1. For each conflict, see what each side meant: `git log --oneline -5 HEAD -- <file>`, `git show`
   for main's commits, `git show REBASE_HEAD` for the ticket's.
2. Edit the file so both changes are there. Where one side reworked code the other added to, put the
   addition into the reworked form. Never drop a side's change, weaken or skip a test, or change an
   expected value to get past a check.
3. `git add` the files, `git rebase --continue`, and repeat until the rebase is over.
4. Build, and run the tests about what conflicted. A fix the merge itself needs goes in a commit of
   its own.
5. End on the same branch, with a clean working tree and every ticket's commits and their
   `Fixes #N` lines still there. The queue then runs the checks itself; if anything is wrong it
   puts the branch back as it was before the rebase.

Resolve it without asking when one result clearly keeps both sides. Give up when the two sides
decide the same thing differently and nothing written says which wins, or when keeping both needs a
design call: that is the owner's. Never push, never touch GitHub, never change another branch, and
fix nothing else you see.

Write the result file named below as JSON:

```json
{ "outcome": "resolved", "summary": "which files conflicted and how each was resolved, 1-3 lines" }
{ "outcome": "gave-up", "summary": "what the two sides disagree on, and the choice the owner has" }
```

It is posted on a public issue: plain words, no code dumps, nothing private.
