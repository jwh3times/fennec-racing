# Moving open issues at launch

**Publish Fennec Racing first, then transfer open issues while both sources are still active.**
GitHub [bars private-to-public transfers][transfer]. The reverse direction is possible, but
public readers without destination access would see a transfer notice instead of the discussion.
Waiting until launch keeps the conversations available and avoids a move that cannot be undone
by transferring back while Fennec Racing is private.

## Before launch

- [Overlays](https://github.com/jwh3times/RaceEngineerOverlays),
  [Insights](https://github.com/jwh3times/apexracers) and
  [Fennec Racing](https://github.com/jwh3times/fennec-racing) share the owner `jwh3times`.
  [GitHub requires the same owner and at least moderate access on both sides][transfer].
  Use the owner account for both moves.
- Inventory open issues by full source URL so matching numbers across products stay distinct.
  Capture labels, milestones and due dates, assignees, project memberships and field values.
  Pre-create matching labels by name and milestones by name **and** due date. Resolve naming
  conflicts between products and record any manual replacements. [GitHub keeps matches][transfer].

## At launch

1. Verify public access. Transfer one issue from each source using [Transfer issue][transfer].
   Record the new URLs and test each old URL signed out. GitHub redirects the original link,
   retains comments and assignees, and notifies mentioned people and teams.
2. Check each project against the inventory. The [transfer documentation][transfer] gives no
   guarantee for project membership or custom fields. [Add missing items by URL][add] and restore
   status, priority and other fields as needed. Retarget repository filters and workflows.
   [Enabling auto-add does not backfill existing matches][auto].
3. Repeat for the remaining open issues. Reconcile unmatched labels and milestones, update
   references that use bare issue numbers and check both source lists for late arrivals.

[transfer]: https://docs.github.com/en/issues/tracking-your-work-with-issues/administering-issues/transferring-an-issue-to-another-repository
[add]: https://docs.github.com/en/issues/planning-and-tracking-with-projects/managing-items-in-your-project/adding-items-to-your-project
[auto]: https://docs.github.com/en/issues/planning-and-tracking-with-projects/automating-your-project/adding-items-automatically
