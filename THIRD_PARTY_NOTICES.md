# Third-party notices

This repository's own license is in `LICENSE`. The files below are kept here under their own license.

## Agent skills

The skills in `.agents/skills/`, and the generated copies in `.claude/skills/`, come from two
sources, and `skills-lock.json` records which skill comes from where. The ones the `shared-skills`
block in `AGENTS.md` installs come from [jwh3times/skills](https://github.com/jwh3times/skills)
(MIT). `handoff` derives in part from Matt Pocock's handoff skill and carries his notice in its
folder (`.agents/skills/handoff/LICENSE`). The rest come from
[mattpocock/skills](https://github.com/mattpocock/skills), under the license below.

```text
MIT License

Copyright (c) 2026 Matt Pocock

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

The shared workflow skills and repository scripts from jwh3times/skills retain this notice.

```text
MIT License

Copyright (c) 2026 Jerry Holland

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Fonts and imagery

Keep the original SIL Open Font License notices with Barlow Condensed, DM Mono
and Inter. The [brand guide](assets/brand/README.md) describes the distribution
review for original artwork. An application license does not clear third-party
assets. Preserve notices beside product dependencies and imported assets.

## Velopack

The Fennec Overlays installer, portable ZIP and update package contain programs from
[Velopack](https://github.com/velopack/velopack) (MIT). Its license is in
`products/overlays/packaging/VELOPACK-LICENSE.txt`, and each package carries a copy.

The programs are also built from Rust crates. `products/overlays/packaging/pack.mjs` gathers their
licenses into the `THIRD-PARTY-NOTICES.txt` that each package carries.

## Community guidelines

The [code of conduct](CODE_OF_CONDUCT.md) retains the Contributor Covenant
attribution and CC BY-SA 4.0 terms. It was adapted for Fennec Racing.
