# Triage labels

The labels and what they mean are in `.agents/skills/open-pr/settings/triage-labels.md`. A skill's
role name is the GitHub label to apply.

## Extra labels

- `blocked` — the issue is waiting on another issue or an external event and cannot be progressed
  now, so nobody should pick it up. It sits beside the five rather than replacing one: the triage
  label still says what the issue will need once unblocked. Remove it in the same change that
  clears the blocker.
