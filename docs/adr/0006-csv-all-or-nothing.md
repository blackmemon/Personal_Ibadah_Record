# 0006 – CSV import is a preview plus an all-or-nothing commit

Strict header, every row checked, preview shown first, one transaction on commit, nothing saved if any row fails, no duplicates on a second upload,
`Replace` mode overwrites by date or month. Export escapes cells that start with `=`, `+`, `-`, `@` (formula injection).
