# Freeze receipt template

Copy this file to `decisions/NNNN-freeze-<surface-name>.md`, fill in every
field, and regenerate the inventory (`python3 scripts/inventory.py`) so the
registry in `inventory.json` matches. The first line must be a `# ` heading.

```markdown
# Freeze receipt NNNN: <surface name>

- Surface: <what is being frozen, in one line>
- Path or repository: <absolute path on this machine and/or repository URL>
- Frozen on: <YYYY-MM-DD>
- Owner: <who is responsible for the frozen tree>
- Successor: <the live surface carrying this work forward, or
  "none yet, owner decision pending">
- Reason: <why the surface is frozen: superseded, duplicate, gap covered
  better elsewhere, or stopped passing the suite>
- Evidence: <the generated record that shows this: inventory entry, gate
  output, or measurement>
- Removal: <only with the owner's word. Name who must give it, or write
  "owner of Smart Foundation">
- Unfreeze condition: <what would have to be true for a successor receipt
  to unfreeze this surface, or "none planned">
```

## Field notes

- **Owner** is a who, not a team name nobody can find. If nobody owns the
  surface, that is the reason it is being frozen, and the Foundation owner
  is the owner of record until a successor names one.
- **Successor** must be a real, already existing surface or the honest
  "none yet" above. A successor that does not exist yet is a plan, not a
  successor; write the plan under Reason instead.
- **Evidence** should be reproducible: an `inventory.json` entry, a gate
  report, or a count a stranger can recompute. "Duplicate of X" should
  name X's path.
