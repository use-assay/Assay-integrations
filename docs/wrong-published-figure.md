# When something we published is wrong

For a wrong claim in [gate-behaviour.md](gate-behaviour.md), or a guard that accepts what it should
refuse.

1. **Decide which it is.** If the guard accepts something it should refuse, follow
   [SECURITY.md](../SECURITY.md) and keep it private until there is a fix.
2. **Write the test first.** It must fail for the reason that was reported.
3. **Fix it, then run `UPDATE_EVIDENCE=1 make evidence`.** Read the difference. Every changed
   figure needs a reason.
4. **Say so in the [changelog](../CHANGELOG.md)**, under "Corrections": what was wrong, since which
   commit, and who is affected.
5. **If a release has the fault**, cut a new one. Leave the old tag where it is, and mark its
   release notes as faulty. People may have pinned it, and a moved tag hides the problem.

A contract that is already deployed keeps the guard it was compiled with. Say plainly that it has
to be rebuilt and redeployed.
