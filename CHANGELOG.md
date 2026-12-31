# Changelog

All notable changes to this project will be documented in this file.

This project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.22.0](https://github.com/noirbizarre/git-tpl/compare/0.21.0..0.22.0) - 2026-12-31

### 💫 Features

- **cli**  🚨 **breaking** Use console-colors to decide when output is colored ([#282](https://github.com/noirbizarre/git-tpl/issues/282)) - ([741dae8](https://github.com/noirbizarre/git-tpl/commit/741dae8120fef99f5b2d9564fe5434e006b69a61))
- **cli**  🚨 **breaking** Use console-colors to decide when output is colored - ([1cbcf1e](https://github.com/noirbizarre/git-tpl/commit/1cbcf1e4b8474e151f217a83d63c52ccfb8f7a78))
- **json** Indent and color `--json` output on a terminal - ([10beb7b](https://github.com/noirbizarre/git-tpl/commit/10beb7bc837bbc116bd984db8b8eeeea3b90fe79))

### 🏗️ Build

- **deps** Update choisir, miette-console and the locked dependencies - ([09278b6](https://github.com/noirbizarre/git-tpl/commit/09278b652f11bcb45ec5c0ed931fab677aa3c909))

### 🧹 Chores

- **tpl** Keep insta in the template answers - ([acb8956](https://github.com/noirbizarre/git-tpl/commit/acb8956ad7e16581960a54adae2ecaecc96251e9))

### Tpl

- Render rust at main - ([c08545c](https://github.com/noirbizarre/git-tpl/commit/c08545c8c4a49c410c5c1acb23976e6161b9750e))

## [0.21.0](https://github.com/noirbizarre/git-tpl/compare/0.20.1..0.21.0) - 2026-12-30

### 💫 Features

- **git** Support SHA-256 repositories ([#275](https://github.com/noirbizarre/git-tpl/issues/275)) - ([0381c45](https://github.com/noirbizarre/git-tpl/commit/0381c4583a4e8b749f65326393709b9198eafdd3))
- **git** Support SHA-256 repositories - ([2a43fb7](https://github.com/noirbizarre/git-tpl/commit/2a43fb7b5ee5facd2c4146b0aae7f7e7c3caa5e1))
- **render**  🚨 **breaking** Upgrade to MiniJinja 3 ([#277](https://github.com/noirbizarre/git-tpl/issues/277)) - ([60f46c1](https://github.com/noirbizarre/git-tpl/commit/60f46c1f4b6b703c23193fd9c1c1bd56c1a5d7aa))

### 🐛 Bug Fixes

- **backport** Accept SHA-256 parent commits - ([4085785](https://github.com/noirbizarre/git-tpl/commit/4085785a6f8927a4b82567bc6cd40a3eb640c50b))
- **ci** Shorten the Windows build path so coverage tests compile ([#274](https://github.com/noirbizarre/git-tpl/issues/274)) - ([a0ba066](https://github.com/noirbizarre/git-tpl/commit/a0ba066d3c841acff1d80ca37da83af257322be3))
- **cli** Tolerate a closed pipe - ([6f87b11](https://github.com/noirbizarre/git-tpl/commit/6f87b1142cb4121498f0067d6d252f06f1273365))
- **cli** Report ignored files from every --dirty command - ([b907649](https://github.com/noirbizarre/git-tpl/commit/b9076493f20f5b082b65d41e2971174253e4d080))
- **config** Share home directory lookup - ([014f229](https://github.com/noirbizarre/git-tpl/commit/014f229d98e5e22b6ef757aad413b56557ea095e))
- **extends** Describe the depth limit as 8 ancestors - ([efd102e](https://github.com/noirbizarre/git-tpl/commit/efd102e7181a54f9644082c320c1e25a00704db3))
- **git** Show why libgit2 failed - ([f266e0a](https://github.com/noirbizarre/git-tpl/commit/f266e0a83ce571daa1cf8648a91629e19887a13e))
- **git** Redact credentials in the object format error - ([b7a79c5](https://github.com/noirbizarre/git-tpl/commit/b7a79c5602e57af9e408f100cfa5dce31e6e1ba8))
- **graph** Ask dependencies in declaration order - ([4c53db3](https://github.com/noirbizarre/git-tpl/commit/4c53db32ada53d6c1b050345f8d77f07d5f857e2))
- **merge** Report conflicts under --quiet - ([1fc5eda](https://github.com/noirbizarre/git-tpl/commit/1fc5eda26f79fa4a9c753ae4dab1f5ceff8069b7))
- **mise** Restore the template baseline from a rendering, not a merge - ([25eb071](https://github.com/noirbizarre/git-tpl/commit/25eb071a340029f0c77d58b95dedfa2b522cc2ac))
- **pull** Refuse staged changes before rendering - ([433f8a1](https://github.com/noirbizarre/git-tpl/commit/433f8a16de1e6b78f6a9c7e539867a2b329be18e))
- **render**  🚨 **breaking** Stop escaping HTML in included partials - ([8fd798c](https://github.com/noirbizarre/git-tpl/commit/8fd798c9283760c90cf75e0ea46b46222ca199f2))
- **resolve** Locate relative parents and children from the project root - ([23be390](https://github.com/noirbizarre/git-tpl/commit/23be390225c7979a348500a1ab497babb4dc064f))
- **template** Accept ./ in note and message paths - ([e48ac6e](https://github.com/noirbizarre/git-tpl/commit/e48ac6e006c84bbbda61ddb098b6d2734376a33a))
- **update** Always emit composedChanged - ([cb2f4f0](https://github.com/noirbizarre/git-tpl/commit/cb2f4f0b50c32fcd8be8aa615c885f9561bde95b))
-  🚨 **breaking** Align commands with their documentation ([#280](https://github.com/noirbizarre/git-tpl/issues/280)) - ([0078885](https://github.com/noirbizarre/git-tpl/commit/00788854fdc123c0438c21bdadb4e92560417a82))
- Correct misleading help texts - ([d47ca9d](https://github.com/noirbizarre/git-tpl/commit/d47ca9d10a32f95167d8b32c820599b57e8aab54))
- Keep long paths whole in error reports - ([f873f42](https://github.com/noirbizarre/git-tpl/commit/f873f42f96f727d612f3c4884839f638decb516e))

### 🔨 Refactor

- Remove duplicated revision and provenance logic - ([c422586](https://github.com/noirbizarre/git-tpl/commit/c42258627d79f123c57c7d3a407b9b15f00829e3))
- Render diagnostics with miette-console ([#279](https://github.com/noirbizarre/git-tpl/issues/279)) - ([85852c2](https://github.com/noirbizarre/git-tpl/commit/85852c2802b38f54d078e1eb0910e34d5bd154f5))
- Render diagnostics with miette-console - ([d9140d4](https://github.com/noirbizarre/git-tpl/commit/d9140d4e03e185285dddb407e17af91c2b1d20ea))

### 📚 Documentation

- **adr** Record later amendments - ([2e6d322](https://github.com/noirbizarre/git-tpl/commit/2e6d322f1f67668a65712bea5ef1798bd7fe2f32))
- **config** Correct the default ref - ([e2de20a](https://github.com/noirbizarre/git-tpl/commit/e2de20a7ba35a8b460d0cd11acb0a92e3e364f40))
- **skill** Correct the agent skill - ([ee8c607](https://github.com/noirbizarre/git-tpl/commit/ee8c60703c70744de1b6b013a580bae43c5d828b))
- Update the contributor guides and code comments - ([17ee88f](https://github.com/noirbizarre/git-tpl/commit/17ee88f953aa3de451b5feae4a9bb42642abbc74))
- Complete the lint, test, answers, status and questions pages - ([d0969a7](https://github.com/noirbizarre/git-tpl/commit/d0969a705fef9f459ca0bf6c5999bbfb9abf3663))
- Correct the determinism and pinning claims - ([8892a92](https://github.com/noirbizarre/git-tpl/commit/8892a929922089442542ba7f36f1ec0a5bf27462))
- Correct init and update behavior - ([5b9e6ae](https://github.com/noirbizarre/git-tpl/commit/5b9e6ae913f6b2516d2d1869596d1aed4b053f59))
- Replace outdated output samples - ([4bd694e](https://github.com/noirbizarre/git-tpl/commit/4bd694e32098c201d7e917b1a8d26bcee5f511fc))
- Correct the installation page - ([e7aa7a7](https://github.com/noirbizarre/git-tpl/commit/e7aa7a7cc9fb7d578d658a7cb594845fa29b19b7))
- Complete the environment variables - ([3fd711c](https://github.com/noirbizarre/git-tpl/commit/3fd711c49dbf5e138c9eb4e3bc5fea61ce1e2875))
- Document data, note, test and compose limits - ([eac20fe](https://github.com/noirbizarre/git-tpl/commit/eac20fe02578a8c9b5a79255b46ecc7a06e683ee))
- Complete the JSON reference - ([84a6daf](https://github.com/noirbizarre/git-tpl/commit/84a6dafa8fde24370b59ec0e28595b2a9e2b6443))
- Correct --json output on command pages - ([24f6337](https://github.com/noirbizarre/git-tpl/commit/24f6337f9a35c66e3c3a6dafc3330d7665bd800d))
- Correct the scope of trust entries - ([defb717](https://github.com/noirbizarre/git-tpl/commit/defb717031646e24783de79bb288f512110d1576))

### 🧪 Tests

- **deps** Bump nix from 0.28.0 to 0.32.0 ([#268](https://github.com/noirbizarre/git-tpl/issues/268)) - ([fe58f97](https://github.com/noirbizarre/git-tpl/commit/fe58f970a898e608a93cc0329e7dde82deff44b6))
- **deps** Bump the rust-dependencies group across 1 directory with 8 updates ([#271](https://github.com/noirbizarre/git-tpl/issues/271)) - ([beab120](https://github.com/noirbizarre/git-tpl/commit/beab120a37bcee1fd64fa75e647ae8b172828beb))
- **deps** Bump jsonschema from 0.46.10 to 0.64.0 ([#269](https://github.com/noirbizarre/git-tpl/issues/269)) - ([9cf649b](https://github.com/noirbizarre/git-tpl/commit/9cf649bfd197f1d6742c1c76c7e2b5d436358a84))

### 🏗️ Build

- **deps** Update rumdl to 0.4.5 - ([da5af75](https://github.com/noirbizarre/git-tpl/commit/da5af75bf2e1437b54a553233b9c6feac32308f6))
- **deps** Update dependencies, tools and the project template ([#276](https://github.com/noirbizarre/git-tpl/issues/276)) - ([968228a](https://github.com/noirbizarre/git-tpl/commit/968228ad21422aa8045bd8ad92e5446ed9989cbb))
- **deps** Update all dependencies - ([561904b](https://github.com/noirbizarre/git-tpl/commit/561904bd723057ee7cee91d7875ada2da1b9772a))
- **deps** Upgrade choisir to 0.5.1 - ([92dc990](https://github.com/noirbizarre/git-tpl/commit/92dc9909c45648a6d71924da3e8baa6baa7ee02e))
- **deps** Upgrade the locked mise tools - ([cc1eb19](https://github.com/noirbizarre/git-tpl/commit/cc1eb1925f789f478a103cb786ac971bbe45ca04))
- **deps** Upgrade git2 to 0.22 and libgit2 to 2.0 - ([f0e3de0](https://github.com/noirbizarre/git-tpl/commit/f0e3de03ac676a08a3eceeeed6749708bdf54530))
- Pin Zensical - ([5974a50](https://github.com/noirbizarre/git-tpl/commit/5974a50f5e94476f785e4d9e9afbfb205355cc27))
- Detect imports in the isolation hooks - ([e524771](https://github.com/noirbizarre/git-tpl/commit/e52477199cc8d63cce1cd5f0ad7721bc5acc4e82))
- Run the commit hooks in mise run ci - ([d2ec7ad](https://github.com/noirbizarre/git-tpl/commit/d2ec7ad0027000b00ee75d8b5355ca3ee2321043))

### 🧹 Chores

- **tpl** Merge latest rust.tpl update - ([314ea65](https://github.com/noirbizarre/git-tpl/commit/314ea65f473ba26fc55e60c08d5e6f52c1aa88cc))

### Tpl

- Render rust at main - ([a110bb5](https://github.com/noirbizarre/git-tpl/commit/a110bb58281fe651a871cdb7f35da00313df5d64))

## [0.20.1](https://github.com/noirbizarre/git-tpl/compare/0.20.0..0.20.1) - 2026-11-30

### 🐛 Bug Fixes

- **answers** Migrate saved scalar answers when question types change ([#265](https://github.com/noirbizarre/git-tpl/issues/265)) - ([78a2895](https://github.com/noirbizarre/git-tpl/commit/78a28953163c6d1c9f40a0cb5fad2a80688ce8e6))

## [0.20.0](https://github.com/noirbizarre/git-tpl/compare/0.19.0..0.20.0) - 2026-11-30

### 💫 Features

- **cli** Add new command to bootstrap a template ([#260](https://github.com/noirbizarre/git-tpl/issues/260)) - ([a7be64e](https://github.com/noirbizarre/git-tpl/commit/a7be64e39f72790006496b7e0422b0d7fe6ca719))
- **eval** Add yesno template filter ([#252](https://github.com/noirbizarre/git-tpl/issues/252)) - ([32b16d3](https://github.com/noirbizarre/git-tpl/commit/32b16d3724b8c11692a8c0c276527bb5cd29da4f))
- **prompt**  🚨 **breaking** Replace demand with choisir ([#253](https://github.com/noirbizarre/git-tpl/issues/253)) - ([381951d](https://github.com/noirbizarre/git-tpl/commit/381951d1694b1969776456ec04dc78f39fe6a6f0))
- **questions** Migrate recorded legacy choice values ([#258](https://github.com/noirbizarre/git-tpl/issues/258)) - ([b878ae8](https://github.com/noirbizarre/git-tpl/commit/b878ae8ff5a0729b251ea1c5a8d26b3e84781146))
- **questions** Migrate recorded legacy choice values - ([1bfc92e](https://github.com/noirbizarre/git-tpl/commit/1bfc92e62a98f281dd295399987cd7859f7f0350))
- **schema** Publish template manifest JSON Schema ([#259](https://github.com/noirbizarre/git-tpl/issues/259)) - ([072ef5f](https://github.com/noirbizarre/git-tpl/commit/072ef5ffac2a5b92a1dd7c3789ae7f170ab5dd79))
- **seed** Add OS login name to prompt defaults ([#250](https://github.com/noirbizarre/git-tpl/issues/250)) - ([ac090ee](https://github.com/noirbizarre/git-tpl/commit/ac090eeec3e5858ecead316648c08fde6c157ad2))
- Reorganize documentation and publish configuration schemas ([#261](https://github.com/noirbizarre/git-tpl/issues/261)) - ([97c7e84](https://github.com/noirbizarre/git-tpl/commit/97c7e848cf977e1d1f1eab3fcf1674100d40dca8))

### 🐛 Bug Fixes

- **diff** Invert changes against an unborn HEAD - ([6c696f7](https://github.com/noirbizarre/git-tpl/commit/6c696f7ec504dca84844f69d31aed740526c70d7))
- **resolve** Keep full local commit pins immutable - ([ea7db5a](https://github.com/noirbizarre/git-tpl/commit/ea7db5a05c208f3ce8a1d3a809f21972453193da))
- **status** Resolve templates with retained one-shot output - ([da963ea](https://github.com/noirbizarre/git-tpl/commit/da963eaa982f6b31111f4bda215cd3599b2a2095))
- **test** Split zero-weight shards evenly by count - ([773f57e](https://github.com/noirbizarre/git-tpl/commit/773f57e5b956e2271967addad7d8327fc376cd93))
- Reconcile rendering edge cases and documentation ([#263](https://github.com/noirbizarre/git-tpl/issues/263)) - ([20ce31f](https://github.com/noirbizarre/git-tpl/commit/20ce31fde6edce00c04807d9c05ed2ba6bceb400))

### 📚 Documentation

- **architecture** Clarify attached ref publication scope - ([741d883](https://github.com/noirbizarre/git-tpl/commit/741d8837a53ff575099e5730ad58f76815c8b6aa))
- **commands** Refresh preview and test side-effect comments - ([2aab9ec](https://github.com/noirbizarre/git-tpl/commit/2aab9ec95004d97901f4b0cba08870b1bf6aea77))
- **compose** Clarify injected question conventions - ([567ab7e](https://github.com/noirbizarre/git-tpl/commit/567ab7e05e1f606e8ed549158d66c3bb8be1e641))
- **config** Distinguish local and remote default refs - ([8b28ac6](https://github.com/noirbizarre/git-tpl/commit/8b28ac6e034479cfded35bfcb294dbeb24f8d562))
- **config** Scope noninteractive exclusions to defaults - ([3d4d188](https://github.com/noirbizarre/git-tpl/commit/3d4d188ff76a59a1e12f86658a2a50b8b1330df8))
- **data** Account for mutable project inputs in reproducibility - ([2db7c01](https://github.com/noirbizarre/git-tpl/commit/2db7c018053d4a0b0272ddc21aa289df6f246a3a))
- **diagnostics** Distinguish strict manifest structures - ([5f5c28a](https://github.com/noirbizarre/git-tpl/commit/5f5c28a40417d6f857238234b4c508062897482a))
- **status** Explain adoption of fetched renderings - ([5fbab6a](https://github.com/noirbizarre/git-tpl/commit/5fbab6a8cf3773966bf9d0669fa7c9024f293a3a))
- **template** Describe actual summary display and metadata - ([89019c8](https://github.com/noirbizarre/git-tpl/commit/89019c8cdec108a1d00959bc01d8288cafde6fd0))

### 🧪 Tests

- **prompts** Fix cancellation readiness race on macOS ([#264](https://github.com/noirbizarre/git-tpl/issues/264)) - ([a75f344](https://github.com/noirbizarre/git-tpl/commit/a75f344795470ba50286c0cf02f05c3c49fabd38))
- **prompts** Stabilize terminal input synchronization on macOS ([#262](https://github.com/noirbizarre/git-tpl/issues/262)) - ([0c3a8d4](https://github.com/noirbizarre/git-tpl/commit/0c3a8d4b2664de35510f3ccfe398c221d853580d))

### 🏗️ Build

- **deps** Update all dependencies ([#254](https://github.com/noirbizarre/git-tpl/issues/254)) - ([a5199e9](https://github.com/noirbizarre/git-tpl/commit/a5199e9832d2f67b7cd93aa8cdf13d1f7027e43e))
- **deps** Update all dependencies - ([c539257](https://github.com/noirbizarre/git-tpl/commit/c539257d7871e385e9582ce6ab4f0e2cb5587537))

### Tpl

- Render rust at main - ([ab6a5a0](https://github.com/noirbizarre/git-tpl/commit/ab6a5a0deb16e9340327bc7cd515825ed8d9ab15))

## [0.19.0](https://github.com/noirbizarre/git-tpl/compare/0.18.0..0.19.0) - 2026-11-27

### 💫 Features

- **seed** Add UTC datetime prompt defaults ([#249](https://github.com/noirbizarre/git-tpl/issues/249)) - ([93afa30](https://github.com/noirbizarre/git-tpl/commit/93afa30b5d2dbbadfd1db821e67f8f65ad643716))

### 🐛 Bug Fixes

- **init**  🚨 **breaking** Replace --init with --create ([#247](https://github.com/noirbizarre/git-tpl/issues/247)) - ([3e9b3a3](https://github.com/noirbizarre/git-tpl/commit/3e9b3a32189e5de0c91ff483c5d3ce3718c0df9c))

## [0.18.0](https://github.com/noirbizarre/git-tpl/compare/0.17.0..0.18.0) - 2026-11-27

### 💫 Features

- **cli** Highlight inline code in colored output ([#242](https://github.com/noirbizarre/git-tpl/issues/242)) - ([2dc083b](https://github.com/noirbizarre/git-tpl/commit/2dc083b044fec45db42db4d3ccd5a0d4fa7342fe))

### 🐛 Bug Fixes

- **answers**  🚨 **breaking** Migrate saved comma-separated list answers ([#239](https://github.com/noirbizarre/git-tpl/issues/239)) - ([fde1480](https://github.com/noirbizarre/git-tpl/commit/fde1480995a1e5b0a036f88e8ad9cffed3db0d64))
- **cli** Align supporting text with parent messages ([#241](https://github.com/noirbizarre/git-tpl/issues/241)) - ([af1530f](https://github.com/noirbizarre/git-tpl/commit/af1530fb96ad115f49493942f06010fd335e1183))
- **eval** Acquire machine seeds only for actual prompts - ([3e1eabf](https://github.com/noirbizarre/git-tpl/commit/3e1eabf8b3f91edf6b4e7be9ae331d3733d2cbd7))
- **init** Preview the requested ref with init preparation - ([88895c6](https://github.com/noirbizarre/git-tpl/commit/88895c66e89e8f1ceb97311fb6451bc5edc17287))
- **provenance** Use portable answer digest framing - ([267fcd6](https://github.com/noirbizarre/git-tpl/commit/267fcd62011564eb42ce76340e2a43946b06e257))
- **questions** Count distinct multi-choice selections - ([b2c63b3](https://github.com/noirbizarre/git-tpl/commit/b2c63b300cf1249935587da065608114e7a1ca29))
- **status** Preserve recorded answer compatibility in child probes - ([7484af0](https://github.com/noirbizarre/git-tpl/commit/7484af094f0ad2d7eb5eee40259062ad07b5607b))
- Align evaluation, previews and documentation ([#243](https://github.com/noirbizarre/git-tpl/issues/243)) - ([bea8676](https://github.com/noirbizarre/git-tpl/commit/bea867658c91d81a3e604aea1693625a0657ede9))

### 📚 Documentation

- **backport** Describe persistent bare acquisition caches - ([6440da9](https://github.com/noirbizarre/git-tpl/commit/6440da96dfc0a3348a95aeed94e1e9f8d98eefcf))
- **cli** Clarify answer flags apply to dirty previews - ([1e7a614](https://github.com/noirbizarre/git-tpl/commit/1e7a61494da04a683108b49ab0db59fed71d0ab6))
- **config** Include composed-child locks in module overview - ([f15da69](https://github.com/noirbizarre/git-tpl/commit/f15da695550db59448a0af2fbc1807d3eafc17a2))
- **config** Scope machine-default Git configuration reads - ([b778f3b](https://github.com/noirbizarre/git-tpl/commit/b778f3bdc14eccb602e23dec77f73c4ee9b46c49))
- **context** Describe shared demand-driven evaluation - ([80838eb](https://github.com/noirbizarre/git-tpl/commit/80838eb12c70233ee4442c109039c26eb56576bc))
- **diff** Explain preservation of project-only additions - ([71fbbb5](https://github.com/noirbizarre/git-tpl/commit/71fbbb5b64a88f74dbc3fc7c0ff0266957c911ba))
- **init** Qualify integration clean-state requirements - ([b4f0342](https://github.com/noirbizarre/git-tpl/commit/b4f0342751aa53d34a6d66650670f206dc5ab50f))
- **init** Explain upward destination repository discovery - ([2f2a51a](https://github.com/noirbizarre/git-tpl/commit/2f2a51adb11c4b586c7b39015c61250b9298ade7))
- **notes** Distinguish note display from ordinary file rendering - ([487a5b1](https://github.com/noirbizarre/git-tpl/commit/487a5b1b36f31f3d847bc9b94cf7992f940f2e1f))
- **skill** Apply backports at their recorded owner base - ([d9a555d](https://github.com/noirbizarre/git-tpl/commit/d9a555df61e1d93fd105dacdaa0ed38603af4160))
- **status** Distinguish unknown availability from freshness - ([feb404c](https://github.com/noirbizarre/git-tpl/commit/feb404cf6582f65dc8ddfcb53730dadb14625e15))
- **switch** Recommend preserving history when changing sources - ([cb4c113](https://github.com/noirbizarre/git-tpl/commit/cb4c113485f3039b17a4c68e696c4a26291cae1d))
- **test** Qualify sandbox Git configuration isolation - ([a53bdc6](https://github.com/noirbizarre/git-tpl/commit/a53bdc662fd288744cd10eaf983ad9dcbd218e06))
- **test** Describe default working-tree input for template root - ([1dacb2c](https://github.com/noirbizarre/git-tpl/commit/1dacb2cb8391d4a8e6ea27bf4e0df8f2a8f6f5b3))

### 🧪 Tests

- **deps** Bump rstest from 0.28.0 to 0.29.0 ([#246](https://github.com/noirbizarre/git-tpl/issues/246)) - ([8ca8cf7](https://github.com/noirbizarre/git-tpl/commit/8ca8cf7203f9556102f47a7b16849042fc6bc2a3))

### 🏗️ Build

- **deps** Bump noyalib from 0.0.59 to 0.0.64 ([#245](https://github.com/noirbizarre/git-tpl/issues/245)) - ([12b7430](https://github.com/noirbizarre/git-tpl/commit/12b7430637b5916fd440d5b49d785adf243f7103))

## [0.17.0](https://github.com/noirbizarre/git-tpl/compare/0.16.0..0.17.0) - 2026-11-23

### 💫 Features

- **backport** Route changes to owning template repositories ([#237](https://github.com/noirbizarre/git-tpl/issues/237)) - ([dd4bf68](https://github.com/noirbizarre/git-tpl/commit/dd4bf68326d653d468065636ab7280d82dd70f91))
- **data** Cache checksum-pinned HTTP sources ([#230](https://github.com/noirbizarre/git-tpl/issues/230)) - ([56fcca8](https://github.com/noirbizarre/git-tpl/commit/56fcca8b834479071a4705966437530fb13e3fe6))
- **log**  🚨 **breaking** Align revision and range syntax with git log ([#215](https://github.com/noirbizarre/git-tpl/issues/215)) - ([9484ee3](https://github.com/noirbizarre/git-tpl/commit/9484ee39e87ed83bcf7c953bbdbd4374c168ca47))
- **manifest** Support one-shot rendered files ([#236](https://github.com/noirbizarre/git-tpl/issues/236)) - ([66136b0](https://github.com/noirbizarre/git-tpl/commit/66136b03eb6e448f8b0d39eabf4cac655013bc49))
- **manifest** Support minimum engine versions ([#234](https://github.com/noirbizarre/git-tpl/issues/234)) - ([4c7460e](https://github.com/noirbizarre/git-tpl/commit/4c7460ea8290145592c3a5dd3eb9fd4d0c9f62d0))
- **merge** Honor Git-configured external merge drivers ([#233](https://github.com/noirbizarre/git-tpl/issues/233)) - ([ce7d956](https://github.com/noirbizarre/git-tpl/commit/ce7d956bd5995a04d96952738b554db518319e0a))
- **pull** Update and merge templates in one command ([#214](https://github.com/noirbizarre/git-tpl/issues/214)) - ([0b31a1e](https://github.com/noirbizarre/git-tpl/commit/0b31a1e77646c64c53b77cabf43d3452bbc10f93))
- **questions** Add primitive value constraints ([#235](https://github.com/noirbizarre/git-tpl/issues/235)) - ([64e0b2f](https://github.com/noirbizarre/git-tpl/commit/64e0b2f04faf54c039458ca0dd4d9e1140b28b82))
- **questions** Add optional multiselect selection bounds ([#222](https://github.com/noirbizarre/git-tpl/issues/222)) - ([89d8ebe](https://github.com/noirbizarre/git-tpl/commit/89d8ebe9e8733df61a6604082697d7f14992d686))
- **switch** Change templates while preserving answers and history ([#229](https://github.com/noirbizarre/git-tpl/issues/229)) - ([ac2b9ab](https://github.com/noirbizarre/git-tpl/commit/ac2b9ab79693d328ce03c79ff932fff723ea6bd6))
- **test**  🚨 **breaking** Store snapshot paths and modes in TOML ([#217](https://github.com/noirbizarre/git-tpl/issues/217)) - ([ac7f31e](https://github.com/noirbizarre/git-tpl/commit/ac7f31e9405cd5ddf722a5ddab406b4bd9d72aaa))
- **test**  🚨 **breaking** Assert evaluated context in template cases ([#211](https://github.com/noirbizarre/git-tpl/issues/211)) - ([1b44c00](https://github.com/noirbizarre/git-tpl/commit/1b44c00cae2928c33609f78bc00dacaea7941ebf))

### 🐛 Bug Fixes

- **ci** Use direct Dev Drive paths and reliable prompt cancellation - ([b89bcc8](https://github.com/noirbizarre/git-tpl/commit/b89bcc8621f30d1691025983b8c6e2894d6a572e))
- **cli** Warn about ignored files in dirty dry-runs - ([38fe4ef](https://github.com/noirbizarre/git-tpl/commit/38fe4ef41168ebcd6a8823b671980548a4eec4cb))
- **compose** Retain module-scoped data provenance - ([7f85735](https://github.com/noirbizarre/git-tpl/commit/7f857357b42ca79000c3afc6febfdd5dfe19f89e))
- **init** Report the persisted template source - ([46c45da](https://github.com/noirbizarre/git-tpl/commit/46c45dab49e66cb6cd2389637d2bc2108e8ff6b1))
- **render** Keep whole-repository output out of partials - ([4b35604](https://github.com/noirbizarre/git-tpl/commit/4b35604f6619d703066638fd971513382ee0083b))
- **render** Reject reserved paths before writing output - ([2d0d3c8](https://github.com/noirbizarre/git-tpl/commit/2d0d3c8d8700612fcbd6c619d3457c0df2ceb3ad))
- **update** Match dry-run and legacy provenance semantics - ([819a616](https://github.com/noirbizarre/git-tpl/commit/819a616ee3fba90ab91c24e062c4ae4c49979780))
- Align rendering safety, provenance and documented behavior ([#238](https://github.com/noirbizarre/git-tpl/issues/238)) - ([543338b](https://github.com/noirbizarre/git-tpl/commit/543338b125652788ad707798ffa81261346fcc8a))

### 📚 Documentation

- **log** Clarify count limits for explicit references - ([71cb177](https://github.com/noirbizarre/git-tpl/commit/71cb17764f6082bf31e487d9bec83e4e102acd9e))
- **skill** Attribute extra merge controls to pull - ([03f1958](https://github.com/noirbizarre/git-tpl/commit/03f19586bab999e4e9df93baa26c4d872324211a))
- **test** Explain skipped write-mode summary counts - ([004148a](https://github.com/noirbizarre/git-tpl/commit/004148a0131701ff4d8e55f568f906a398ab3850))
- Clarify explicit automatic publication consent - ([54d763d](https://github.com/noirbizarre/git-tpl/commit/54d763d2bcf1c9b449ace4713504b7952785ca9e))
- Scope diagnostic guarantees to runtime failures - ([b2744bc](https://github.com/noirbizarre/git-tpl/commit/b2744bc5154fb2c354c5a5c6d7de2b1501e5b019))
- Show completed empty-repository attachment history - ([710e398](https://github.com/noirbizarre/git-tpl/commit/710e39856b9b1815a6d57a46eee26a254c79811a))
- Align loading descriptions with demand evaluation - ([c2cbea0](https://github.com/noirbizarre/git-tpl/commit/c2cbea0b9b9dd6b4f4280b84f5a25fe5318d676c))
- Correct project data provenance rationale - ([254dcef](https://github.com/noirbizarre/git-tpl/commit/254dcef1a156595a53b31ef4a88017370de24d47))
- Include one-shot history in reproduction inputs - ([7b0cbb8](https://github.com/noirbizarre/git-tpl/commit/7b0cbb83d5ff2d7f5c9a5a4fc3bb866d7f563a7a))
- Qualify non-executing merge preview guarantees - ([a078bd3](https://github.com/noirbizarre/git-tpl/commit/a078bd3518630a5868010dfcc668d9e416c41d70))
- Distinguish release tags from immutable pins - ([811fe6b](https://github.com/noirbizarre/git-tpl/commit/811fe6bd1c2d62364a0a96e945198f71a45f7634))
- Avoid pinning an outdated GitTPL action version in README ([#227](https://github.com/noirbizarre/git-tpl/issues/227)) - ([958dc0b](https://github.com/noirbizarre/git-tpl/commit/958dc0b0208d5c00ccb7175fd55b9b96b40b439a))

### 🧪 Tests

- **data** Assert revision diagnostics without terminal wrapping - ([e24e938](https://github.com/noirbizarre/git-tpl/commit/e24e93821ca7692819794a500bbafa6ed7b629d7))
- **init** Update recorded-source output snapshots - ([40aa203](https://github.com/noirbizarre/git-tpl/commit/40aa203d3049dc86cbe517004635cd4a6ba0a5a2))

### 🏗️ Build

- **deps** Update Cargo and mise locks - ([472247c](https://github.com/noirbizarre/git-tpl/commit/472247c562d4279c8d78cc7e075396fa359e113c))
- **deps** Update mise.lock - ([37f3d63](https://github.com/noirbizarre/git-tpl/commit/37f3d63980121c7dc3b74de8b54597a57762969f))
- **deps** Update mise.lock - ([607a4f7](https://github.com/noirbizarre/git-tpl/commit/607a4f7e6b35059526f17d33f9f12337b2fed3b8))

### 🧹 Chores

- **tpl** Merge latest rust.tpl update - ([fb74aa8](https://github.com/noirbizarre/git-tpl/commit/fb74aa8676a35356bc3e50e3b774c80b67917062))
- **tpl** Merge latest rust.tpl update - ([2a3acca](https://github.com/noirbizarre/git-tpl/commit/2a3accaefc7e2792fac11fa31fdc14b5d0d8c0a1))
- Update template and locked dependencies ([#232](https://github.com/noirbizarre/git-tpl/issues/232)) - ([5c08711](https://github.com/noirbizarre/git-tpl/commit/5c0871103d661211a781905524b36fbb19972018))

### Tpl

- Render rust at main - ([9b988a9](https://github.com/noirbizarre/git-tpl/commit/9b988a9a242e6187953f78b2d67bffbbd38decc6))
- Render rust at main - ([0027a55](https://github.com/noirbizarre/git-tpl/commit/0027a559461c344fc12148869102ea40feed5e98))
- Render rust at main - ([0636758](https://github.com/noirbizarre/git-tpl/commit/06367582cbc7a15d07f0126da9384a1f65a2f2c2))

## [0.16.0](https://github.com/noirbizarre/git-tpl/compare/0.15.0..0.16.0) - 2026-11-03

### 💫 Features

- **cli** Render template notes as Markdown ([#199](https://github.com/noirbizarre/git-tpl/issues/199)) - ([d1ab9b4](https://github.com/noirbizarre/git-tpl/commit/d1ab9b4c3a1c1b8a8f662b7513701a3147498146))
- **cli** Add built-in help and consistent clap colors ([#198](https://github.com/noirbizarre/git-tpl/issues/198)) - ([47083df](https://github.com/noirbizarre/git-tpl/commit/47083df454da6a5650d6e5e9cbb9c6dc50b3adcb))
- **resolve** Cache Git source repositories across runs ([#207](https://github.com/noirbizarre/git-tpl/issues/207)) - ([09e523f](https://github.com/noirbizarre/git-tpl/commit/09e523fd149641a4eb600fc270812ec37e8e14cc))
- **testing** Add declarative migration assertions ([#208](https://github.com/noirbizarre/git-tpl/issues/208)) - ([50f9091](https://github.com/noirbizarre/git-tpl/commit/50f9091d2bf010c848eb0ea88849108d47dbf0a6))

### 🐛 Bug Fixes

- **answers** Apply personal prompt defaults without a project - ([6a19f85](https://github.com/noirbizarre/git-tpl/commit/6a19f85b6abed8ddf4beab524ea69646f46eb422))
- **aur** Replace full test suite with a version smoke check ([#196](https://github.com/noirbizarre/git-tpl/issues/196)) - ([e99afd1](https://github.com/noirbizarre/git-tpl/commit/e99afd117391177a4b7f41cf4c9100a8eb6088e1))
- **backport** Invalidate hunk selections when file contents change - ([5aad739](https://github.com/noirbizarre/git-tpl/commit/5aad7394f5807626f88cab3358e48f55206cb426))
- **cli** Require dirty previews for answer overrides - ([bd59c8c](https://github.com/noirbizarre/git-tpl/commit/bd59c8c0e868b4c7ee1dc7ae384981565d5e22c9))
- **data** Preserve dot-prefixed template data paths - ([b56e374](https://github.com/noirbizarre/git-tpl/commit/b56e374527b523dd490479d7d652f25124e9676f))
- **diagnostics** Correct composition declaration guidance - ([f25af8a](https://github.com/noirbizarre/git-tpl/commit/f25af8a1e5613e3c3d27a8ad165cde8c88111957))
- **diff** Bind native presentation to the opened repository - ([8dbe0fd](https://github.com/noirbizarre/git-tpl/commit/8dbe0fd229f59997ea8ed32eab5061efdd67ccfc))
- **eval** Resolve template data only when accessed - ([8b53b0d](https://github.com/noirbizarre/git-tpl/commit/8b53b0db8354cdb6d8996b8f64b240a4ee2907d5))
- **eval** Validate default answer types consistently - ([ca241d3](https://github.com/noirbizarre/git-tpl/commit/ca241d30fa0afa2685adaf1a9a4a1f245f005bc5))
- **git** Normalize dirty snapshot path aliases - ([76aab6f](https://github.com/noirbizarre/git-tpl/commit/76aab6f7f1915b8d13d49de53c47ef7bacd1804f))
- **git** Retain tracked ignored paths in dirty snapshots - ([0b91fe7](https://github.com/noirbizarre/git-tpl/commit/0b91fe797696ca71687ed9b8a7b3fa51b04221e5))
- **git** Report server-rejected push updates - ([22ba0f9](https://github.com/noirbizarre/git-tpl/commit/22ba0f91324fee8a8acce98035cab8c3c78ed152))
- **lint** Retain diagnostic findings in quiet mode - ([0ff52da](https://github.com/noirbizarre/git-tpl/commit/0ff52da782fc09f5fba3d138221e5946b96a1ec4))
- **merge** Support fast forwards on detached HEAD - ([76901de](https://github.com/noirbizarre/git-tpl/commit/76901de283ac8ee02807a40f72d72a0a6c57ff35))
- **preview** Report ignored answer keys in dirty previews - ([0728b7f](https://github.com/noirbizarre/git-tpl/commit/0728b7f02874c24b409ae8c702d01c7ed5792525))
- **questions** Expose list-item validation in JSON schema - ([8ac58f0](https://github.com/noirbizarre/git-tpl/commit/8ac58f02a5eb30d4b27c330c6f68af527299f4f9))
- **show** Fail when output cannot be written - ([6545670](https://github.com/noirbizarre/git-tpl/commit/65456704e5890ad5bed81182e1afb74d3eaa90c2))
- **show** Recommend rendered inventory in missing-path help - ([6d338b6](https://github.com/noirbizarre/git-tpl/commit/6d338b6ee9323366f922826f40d2f7ae2c17f4f2))
- **status** Exclude internal commits from rendering counts - ([1087f51](https://github.com/noirbizarre/git-tpl/commit/1087f5181db6bed092acd25c2d1620d6cb6fc45c))
- **test** Honor global command opt-out outside repositories - ([2d268b6](https://github.com/noirbizarre/git-tpl/commit/2d268b6967a15c612e2480499303eb081fb7285f))
- **update** Validate migration moves during dry runs - ([a6b10c4](https://github.com/noirbizarre/git-tpl/commit/a6b10c484cc321ae78caa157f47f08239605bd8b))
- **update** Publish clean provenance after dirty renderings - ([dd11b5f](https://github.com/noirbizarre/git-tpl/commit/dd11b5feb2cddcad6df2c699d8c11be200ba320f))
- **update** Predict child-lock repairs in dry runs - ([9ff4aef](https://github.com/noirbizarre/git-tpl/commit/9ff4aef555b84b2bad2e8c4630250c981dfc8f1f))
- Reconcile consistency changes with full CI contracts - ([360ef2b](https://github.com/noirbizarre/git-tpl/commit/360ef2b2f424eed0844ae17d976f6fbfe68636b5))

### 📚 Documentation

- **backport** Clarify early hunk-listing refusals - ([3926c52](https://github.com/noirbizarre/git-tpl/commit/3926c52fcd0a5f645fc0baef86bf353d7349fe87))
- **cache** Update source repository lifecycle descriptions - ([65330a3](https://github.com/noirbizarre/git-tpl/commit/65330a3f0ec58b3d547227bcaf00c8f315441d73))
- **cli** Complete the global flags reference - ([666544e](https://github.com/noirbizarre/git-tpl/commit/666544e35843ecef66f06804aa944f552041a49e))
- **contributing** Describe current release orchestration - ([6c0939b](https://github.com/noirbizarre/git-tpl/commit/6c0939b651d38020b93a6a16ffd1ea9fa22f7a12))
- **data** Distinguish mutable tags from immutable pins - ([52465d7](https://github.com/noirbizarre/git-tpl/commit/52465d7695683554f9964d535d91cdef7a542c7b))
- **data** Account for existing project-local inputs - ([5ae070c](https://github.com/noirbizarre/git-tpl/commit/5ae070c1c214a307052e929de7b7c37112125aaf))
- **development** Synchronize operational invariants - ([59d9267](https://github.com/noirbizarre/git-tpl/commit/59d926703cc0f613f14b69bcb60d432553ae5cbc))
- **diff** Qualify native merge preview equivalence - ([3382a01](https://github.com/noirbizarre/git-tpl/commit/3382a0106eb27b8f47db65067a8c9b93852b560e))
- **diff** Describe dirty preview prompt conditions - ([7754735](https://github.com/noirbizarre/git-tpl/commit/7754735a40268f8869ab2b8188e806425a95470b))
- **discovery** Standardize template repository topics ([#205](https://github.com/noirbizarre/git-tpl/issues/205)) - ([f3cc291](https://github.com/noirbizarre/git-tpl/commit/f3cc291563cc44f30bbae2bbb1006a487e11c6f1))
- **init** Explain no-merge attachment commits - ([458b6e0](https://github.com/noirbizarre/git-tpl/commit/458b6e00c4251da04d095a48f5103a112efb7f49))
- **init** Qualify orphan creation during reattachment - ([1c80e7c](https://github.com/noirbizarre/git-tpl/commit/1c80e7c4cf673931404adf44e1809594d6964ae0))
- **install** Describe AUR executable smoke checks - ([2d615e3](https://github.com/noirbizarre/git-tpl/commit/2d615e34befef88ebe0a1162f8e05146b9729fd9))
- **merge** Explain no-commit fast-forward behavior - ([ec624bb](https://github.com/noirbizarre/git-tpl/commit/ec624bba5e7bdf673dd0548b62803ca01a16f913))
- **merge** Describe external merge-driver limitations - ([e73e2db](https://github.com/noirbizarre/git-tpl/commit/e73e2dba7642ea3d7a6a5a01f061fcd8adcb31ae))
- **quickstart** Create project beside its template - ([418ba1a](https://github.com/noirbizarre/git-tpl/commit/418ba1a5a692ff113b95cb56d2e00aaaf32a5293))
- **render** Describe preserved Git file kinds and modes - ([8cce5fe](https://github.com/noirbizarre/git-tpl/commit/8cce5fed22d475e4c92a53b792f09bac5ecb2055))
- **templates** Correct interactive re-answering recipe - ([2951a17](https://github.com/noirbizarre/git-tpl/commit/2951a1766026bf5a5cf8ece9ea55eb62c13b9b41))
- **templates** Clarify flat partial inheritance lookup - ([71795e8](https://github.com/noirbizarre/git-tpl/commit/71795e8a4ec9b2c650590c914767174bfc7c1f96))
- **templates** Make module iteration examples executable - ([1adc5de](https://github.com/noirbizarre/git-tpl/commit/1adc5de89c56a6572202d910ea4f59907f167be9))
- **test** Clarify migration sandbox execution - ([bf632e9](https://github.com/noirbizarre/git-tpl/commit/bf632e9543662673ec7b9f77a4c0b718a2be6aa4))
- **test** Fix templated command argument example - ([b4d9294](https://github.com/noirbizarre/git-tpl/commit/b4d9294dc4b2ec281dd1450f458d4a700bc8e947))
- **test** Describe effective child colour policy - ([0783878](https://github.com/noirbizarre/git-tpl/commit/07838788774ab1efef5ae10d98a31811a15fec31))
- **test** Distinguish ancestor and case data trust - ([f763d49](https://github.com/noirbizarre/git-tpl/commit/f763d49f583d2286ff059abe273d3ee87a536d40))
- **update** Qualify automatic push behavior - ([8202bbb](https://github.com/noirbizarre/git-tpl/commit/8202bbbdf121516d434ddd459eaba733f81d7c05))
- Replace ASCII diagrams with Mermaid - ([a108751](https://github.com/noirbizarre/git-tpl/commit/a1087516dc8db64556235d03bc6cd34f1062d5a5))
- Fix documentation build warnings - ([99a112e](https://github.com/noirbizarre/git-tpl/commit/99a112e780613adfec1bb066fdf9950a7ec168ed))
- Scope no-execution guarantees to render operations - ([1219151](https://github.com/noirbizarre/git-tpl/commit/12191514d74fbb2aa4f27a50d043aa174b3eeeaf))
- Clarify standalone interactivity preference scope - ([4f533f2](https://github.com/noirbizarre/git-tpl/commit/4f533f2cbd903d5dffaf0444c69acdee84ef6a15))
- Qualify update worktree isolation guarantees - ([e357a47](https://github.com/noirbizarre/git-tpl/commit/e357a478069b1fb2cf7cb1da3839d427f770ea20))
- Correct fresh-clone rendered-ref recovery guidance - ([ccb5894](https://github.com/noirbizarre/git-tpl/commit/ccb5894e7fc81cda049b2beafed98a1048c3a316))

### 🧪 Tests

- **init** Inspect attached refs without rendering flags - ([05e3cfd](https://github.com/noirbizarre/git-tpl/commit/05e3cfde50281752d680f7975388a949404726b0))
- **log** Isolate clean provenance recovery from file modes - ([4ddccb6](https://github.com/noirbizarre/git-tpl/commit/4ddccb6700ed38f1b18bb54b00c8ad8d1b861e5b))

### 🔧 CI

- **ship** Adopt single-job release orchestration ([#194](https://github.com/noirbizarre/git-tpl/issues/194)) - ([6ae9058](https://github.com/noirbizarre/git-tpl/commit/6ae90588092b71d685e249cdd569598c9a9b4d6e))

## [0.15.0](https://github.com/noirbizarre/git-tpl/compare/0.14.3..0.15.0) - 2026-10-29

### 💫 Features

- **action** Install git-tpl in GitHub Actions ([#185](https://github.com/noirbizarre/git-tpl/issues/185)) - ([7b16cee](https://github.com/noirbizarre/git-tpl/commit/7b16ceeded895b40ca9a271630a74bf9f3c42994))
- **log** Show applied template source history ([#191](https://github.com/noirbizarre/git-tpl/issues/191)) - ([604b7b4](https://github.com/noirbizarre/git-tpl/commit/604b7b4b23bc7a44e51d68e33096dc4e37a98f5e))

### 🐛 Bug Fixes

- **answers**  🚨 **breaking** Preserve typed answer inputs - ([20ecf6c](https://github.com/noirbizarre/git-tpl/commit/20ecf6c968241a462a5c2c3cdec9c458cfadd07a))
- **backport** Reject changes owned by other template repositories - ([f4b4316](https://github.com/noirbizarre/git-tpl/commit/f4b4316e30dd987d8fd014c68c63d20e79e5dcc4))
- **compose** Retain nested diagnostic metadata - ([dec2ea2](https://github.com/noirbizarre/git-tpl/commit/dec2ea22820e7aeb6082293a75c9aaa451d5855b))
- **compose** Keep parent trust scoped to parent requests - ([3f55763](https://github.com/noirbizarre/git-tpl/commit/3f55763ae5944b66a435ab65910c32c72a9434bc))
- **config**  🚨 **breaking** Anchor local template sources to the project root - ([621192b](https://github.com/noirbizarre/git-tpl/commit/621192b6186bd64f9bc90ecd12434d9800e2c28e))
- **data** Validate every declaration on cache hits - ([431668c](https://github.com/noirbizarre/git-tpl/commit/431668c389bfdd9ae33a275c863f8b5b4a7191c1))
- **diff** Honor native Git diff tooling ([#190](https://github.com/noirbizarre/git-tpl/issues/190)) - ([3478c65](https://github.com/noirbizarre/git-tpl/commit/3478c65aa3a4e13aef6d1c1a33b142feacb457bf))
- **extends** Resolve commit pins without branch fallback - ([6237fa0](https://github.com/noirbizarre/git-tpl/commit/6237fa030136ae7da0569b127afca48faf793f9b))
- **fetch** Distinguish missing local and remote refs - ([ba3a1ff](https://github.com/noirbizarre/git-tpl/commit/ba3a1ff06724926cdf94624468e8f4f7b42a7382))
- **git** Reject stale rendered-ref publication - ([b890e07](https://github.com/noirbizarre/git-tpl/commit/b890e077012366021c2d0c79759d6ad6aebb2351))
- **git** Protect local files during fast-forward merges - ([467b98c](https://github.com/noirbizarre/git-tpl/commit/467b98c818a3a5737fb89b6e23744cbde3c08941))
- **init** Honor trust and render errors in dry runs - ([9142f1c](https://github.com/noirbizarre/git-tpl/commit/9142f1ca4ef665f4e5145c02377b240bfa7dd524))
- **init** Refuse attachment commits over staged changes - ([4343d39](https://github.com/noirbizarre/git-tpl/commit/4343d391f7d9d230afc42f3c345241eeb9634193))
- **lint** Check partial and inherited output syntax - ([d39130a](https://github.com/noirbizarre/git-tpl/commit/d39130acb8cb3f94b0d4fee57175731659ed026c))
- **merge** Preserve local changes when aborting - ([4cc17a4](https://github.com/noirbizarre/git-tpl/commit/4cc17a43e86ce129cd935409d87fa608c4c0b9e0))
- **preview** Ignore obsolete recorded answers in strict mode - ([b16edea](https://github.com/noirbizarre/git-tpl/commit/b16edeace85a2d3837a6b1ab501993bb79821482))
- **questions** Share origin-aware choice resolution - ([7d86f04](https://github.com/noirbizarre/git-tpl/commit/7d86f0462dbfb99d8e1796f208009734681be0b0))
- **refs** Stop recommending ineffective divergence recovery - ([78c23b1](https://github.com/noirbizarre/git-tpl/commit/78c23b126c96c5013e7d9dc9be15d3f8b0a79afa))
- **render** Resolve caller-selected output parent aliases - ([3cf09be](https://github.com/noirbizarre/git-tpl/commit/3cf09be94cc1a9b54226aa9c70d286ccc4823c82))
- **render**  🚨 **breaking** Preserve symlinks across committed and dirty inputs - ([c22b394](https://github.com/noirbizarre/git-tpl/commit/c22b3945ad76cf3a0e10feb6a97062e5cae5b5b2))
- **update** Save configuration only when values change - ([c380e7a](https://github.com/noirbizarre/git-tpl/commit/c380e7a5b8d6c678d2fadc203741c0ff853a0de7))
- Harden interactions between consistency corrections - ([571d836](https://github.com/noirbizarre/git-tpl/commit/571d836b7e417b56937120052f16b08c9ab4d4c3))

### 📚 Documentation

- **cli** Clarify parser failures outside JSON reporting - ([8387f3e](https://github.com/noirbizarre/git-tpl/commit/8387f3e883645acd74601a3b90ba0ef8902d1645))
- **compose** Clarify child answer forwarding exceptions - ([f8b546f](https://github.com/noirbizarre/git-tpl/commit/f8b546f7d958f30f649579fc6d72823fd9071759))
- **data** Identify the project root for local paths - ([287a8eb](https://github.com/noirbizarre/git-tpl/commit/287a8eba0902a5f8f7eb5436650997120ca7366d))
- **dev** Classify backport helpers as internal mechanisms - ([e984079](https://github.com/noirbizarre/git-tpl/commit/e984079e26b11d61e6c32ecbba0e16f0054655a6))
- **extends** Clarify inspection commands require persistent trust - ([4203b43](https://github.com/noirbizarre/git-tpl/commit/4203b435253d3cc363746b45e282be207b54add9))
- **init** Distinguish re-questioning from answer overrides - ([97eb6e2](https://github.com/noirbizarre/git-tpl/commit/97eb6e2d30e636a2dcbf15b7ebe5f808ee48fc51))
- **install** Distinguish ancillary files from binary installation - ([0eaa14b](https://github.com/noirbizarre/git-tpl/commit/0eaa14b50e51e0ad3b111d8b4f2da1eda3c75459))
- **json** Describe update dry-run payload fields - ([b33cdd4](https://github.com/noirbizarre/git-tpl/commit/b33cdd40a11a977f993672712c40313ff3724042))
- **json** Distinguish raw notes from sanitized presentation - ([b120dbf](https://github.com/noirbizarre/git-tpl/commit/b120dbf38ebedab1a927b21a9a8db40d80e1cf95))
- **lint** Qualify network access for remote ancestors - ([96f970c](https://github.com/noirbizarre/git-tpl/commit/96f970c005f62e47adfc1e03378f02add3966dab))
- **lint** Correct skipped-question default output - ([9cebe7a](https://github.com/noirbizarre/git-tpl/commit/9cebe7a5fe0449eb93e291e816423007a7773276))
- **lint** Pin hook examples to an existing release - ([ac07768](https://github.com/noirbizarre/git-tpl/commit/ac077684b2a5af65544d75e87be35343cb80de96))
- **lint** Remove runtime data-loading claims - ([3335c3b](https://github.com/noirbizarre/git-tpl/commit/3335c3bc27e9948729d8dfcf531011324536c770))
- **questions** Clarify the render-root override - ([8c8bc70](https://github.com/noirbizarre/git-tpl/commit/8c8bc70fd49e6f7c2360d60010c9ffbc98143d98))
- **refs** Recognize explicit automatic-push consent - ([84ed591](https://github.com/noirbizarre/git-tpl/commit/84ed591772495ccd91b3f07e783e0be416d02ce6))
- **refs** Explain explicit rendered-ref restoration - ([1bcd67f](https://github.com/noirbizarre/git-tpl/commit/1bcd67f0964e93042d18a3db5f25b96fea3ff631))
- **skill** Distinguish negative reports from diagnostic failures - ([8afea0c](https://github.com/noirbizarre/git-tpl/commit/8afea0c4d295477cf34f830a24a9b2f17c57afb5))
- **status** Explain conservative dirty-template drift - ([4329600](https://github.com/noirbizarre/git-tpl/commit/432960086352b9df03fa7e791a5b5ff98ae7e5df))
- **update** Qualify identical-tree no-op behavior - ([e9842b7](https://github.com/noirbizarre/git-tpl/commit/e9842b7264f1ef071c60260b69a96d480a0bb2fc))

### 🧪 Tests

- **compose** Quote Windows trust paths literally - ([b17c7e8](https://github.com/noirbizarre/git-tpl/commit/b17c7e8503fb98c629581e9af72b6420161842a4))

### 🔧 CI

- Validate release setup in the lint job - ([4dd4e35](https://github.com/noirbizarre/git-tpl/commit/4dd4e35fe16125b7dd72cfef9ce6ad2068ed496d))

### 🧹 Chores

- **tpl** Attach rust.tpl and adopt compatible tooling ([#192](https://github.com/noirbizarre/git-tpl/issues/192)) - ([5b7f35f](https://github.com/noirbizarre/git-tpl/commit/5b7f35ff56018181bc1269fc3b0743209e95355c))
- **tpl** Attach rust.tpl and adopt compatible tooling - ([bab5bae](https://github.com/noirbizarre/git-tpl/commit/bab5baecd3f7db623013ab16f572604c67bdb6db))

### Tpl

- Render rust at main - ([c1c5141](https://github.com/noirbizarre/git-tpl/commit/c1c5141d83fd123987375c317e03d5f9e5685ffa))

## [0.14.3](https://github.com/noirbizarre/git-tpl/compare/0.14.2..0.14.3) - 2026-10-17

### 🐛 Bug Fixes

- **compose** Support configurable module output roots ([#183](https://github.com/noirbizarre/git-tpl/issues/183)) - ([552f450](https://github.com/noirbizarre/git-tpl/commit/552f45084e4fc3c4c6067d3ae687087451f64d07))

## [0.14.2](https://github.com/noirbizarre/git-tpl/compare/0.14.1..0.14.2) - 2026-10-17

### 🐛 Bug Fixes

- **compose** Allow shared module IDs across lists ([#181](https://github.com/noirbizarre/git-tpl/issues/181)) - ([8227e5f](https://github.com/noirbizarre/git-tpl/commit/8227e5fd619b72787eaf62d732eeebe5f1737301))

## [0.14.1](https://github.com/noirbizarre/git-tpl/compare/0.14.0..0.14.1) - 2026-10-17

### 🐛 Bug Fixes

- **update** Handle missing template source revisions ([#178](https://github.com/noirbizarre/git-tpl/issues/178)) - ([df1ddc3](https://github.com/noirbizarre/git-tpl/commit/df1ddc38427221811e3a747ec017d16cea07031a))

## [0.14.0](https://github.com/noirbizarre/git-tpl/compare/0.13.0..0.14.0) - 2026-10-11

### 💫 Features

- **backport** Select hunks without a terminal - ([196207b](https://github.com/noirbizarre/git-tpl/commit/196207bed024dc1a06ef104329f4515008a56639))
- **templates** Compose sibling templates with tracked refs and list answers ([#173](https://github.com/noirbizarre/git-tpl/issues/173)) - ([4442db8](https://github.com/noirbizarre/git-tpl/commit/4442db8c01bf2b78b9e4edd37afa99ad3436e4d0))

### 🐛 Bug Fixes

- **data** Reject project-local symlink escapes - ([e63d75a](https://github.com/noirbizarre/git-tpl/commit/e63d75a300c954c72abc3519f16c6ee43b6ed265))
- **init** Preserve rendered ref ancestry on forced reattachment - ([a0e864c](https://github.com/noirbizarre/git-tpl/commit/a0e864ca744d459de2fda4f527a25fde2b73e567))
- **update** Preview migration-only and configuration-only changes - ([a0ba7ae](https://github.com/noirbizarre/git-tpl/commit/a0ba7ae1e7df984fd575e8a99a9661ce2eed38e9))
- **update** Record new answers on unchanged renders - ([960c8fe](https://github.com/noirbizarre/git-tpl/commit/960c8fed1adc28c0544c254b15e2ec4c056ae1b2))
- **update** Exempt recorded answers from strict validation - ([bd20de5](https://github.com/noirbizarre/git-tpl/commit/bd20de50ec3d9e975777e4bd18dda3c11f3fc1fe))
- **update** Apply invocation-only reference to real updates - ([7d1be0c](https://github.com/noirbizarre/git-tpl/commit/7d1be0c226c0398c7c5595bbb972c598163c563c))

### 🔨 Refactor

- **revision** Share formatting below operations - ([3bd4d58](https://github.com/noirbizarre/git-tpl/commit/3bd4d580bbd22a2b15e31756539bd2bec4101bb1))

### 📚 Documentation

- **adr** Annotate unmatched user defaults behavior - ([8a65e1c](https://github.com/noirbizarre/git-tpl/commit/8a65e1ce4ed5042408a376499af1782d2b3b565e))
- **config** Include GitHub Actions environment variable - ([5ebe915](https://github.com/noirbizarre/git-tpl/commit/5ebe91547ac3f780c0f346f58355ac1ba68ac504))
- **config** Tie new ref history to resolved template id - ([d5d1deb](https://github.com/noirbizarre/git-tpl/commit/d5d1deb59c6019dc0fde9a3dd008f0c9fcbf2c69))
- **init** Describe expanded source in output - ([d7bb637](https://github.com/noirbizarre/git-tpl/commit/d7bb637a0a0e997a1675d23714916af8f1e70583))
- **json** Describe binary files in backport skipped list - ([80ae1b0](https://github.com/noirbizarre/git-tpl/commit/80ae1b089b70aaa24f88d82875e9a9709ad25ba9))
- **lint** Clarify remote template network access - ([c6d462e](https://github.com/noirbizarre/git-tpl/commit/c6d462e2c3d4c2cc16e5779e2285d9114a23bc8f))
- **model** Qualify identical-tree no-commit rule - ([5d1b37e](https://github.com/noirbizarre/git-tpl/commit/5d1b37e35862cda0b2c4547e022689e8f28cdd61))
- **push** Explain opt-in automatic template ref pushes - ([0b48727](https://github.com/noirbizarre/git-tpl/commit/0b48727e222dc59a76d1c45a32bd482c08580253))
- **skill** Distinguish suppressed narration from warnings - ([a4353ae](https://github.com/noirbizarre/git-tpl/commit/a4353ae28d73a460a1d173e8248ca6079ccd7a09))
- **skill** Use diff payload for change line counts - ([6279355](https://github.com/noirbizarre/git-tpl/commit/627935527ca7e8ca1a4bfd1d89231b2c036019af))
- **skill** Add the synchronize workflow - ([0247600](https://github.com/noirbizarre/git-tpl/commit/02476007fb2aecb8cd45bf802c947785d84bbd9e))
- **status** Include moved composed children in pending status - ([8ceeb2c](https://github.com/noirbizarre/git-tpl/commit/8ceeb2ccf2280675bc6cadc72e0db73683fc6ff1))
- **templates** Use update for repeat scratch renders - ([843770f](https://github.com/noirbizarre/git-tpl/commit/843770ff9655c335c8650af65e13fa04082c2f63))
- **test** Distinguish sandbox writes from update rendering - ([8bbc4eb](https://github.com/noirbizarre/git-tpl/commit/8bbc4ebcfd32413d3c7caa717c3dcc095bf63f7f))
- **test** Make example assertions compatible - ([bb74a03](https://github.com/noirbizarre/git-tpl/commit/bb74a0386f64ff1f4c8ab72a77e0cb1df4223e2f))
- **update** Clarify unstaged answer recording - ([bf7ec33](https://github.com/noirbizarre/git-tpl/commit/bf7ec3322c1c885e269886ca4f078351534171b3))

## [0.13.0](https://github.com/noirbizarre/git-tpl/compare/0.12.1..0.13.0) - 2026-09-06

### 💫 Features

- **lint** Expose git tpl lint as a prek/pre-commit hook ([#151](https://github.com/noirbizarre/git-tpl/issues/151)) - ([06a7b28](https://github.com/noirbizarre/git-tpl/commit/06a7b28752995f1d399176865c68dedfc8163b68))
- **template** Implement template inheritance (`[extends]`) ([#157](https://github.com/noirbizarre/git-tpl/issues/157)) - ([258a641](https://github.com/noirbizarre/git-tpl/commit/258a6416ca7d13322c49b64b2e9e1961548bc510))
- **testing** Balance a test suite across a CI matrix with --shard/--record-durations - ([8618467](https://github.com/noirbizarre/git-tpl/commit/86184678770f17ccdf8450d5bbc0c46f26af5b4b))
- **testing** Report progress as GitHub Actions workflow commands - ([a093a87](https://github.com/noirbizarre/git-tpl/commit/a093a87b4fa16c9768bf74820f74627422f91a57))
- **testing** Let a test case ask for an isolated Git sandbox ([#156](https://github.com/noirbizarre/git-tpl/issues/156)) - ([a6460cb](https://github.com/noirbizarre/git-tpl/commit/a6460cb413a1e56b14d4190d5b53e0b4fce6756b))

### 🐛 Bug Fixes

- **diagnostics** Add help text to Cancelled variants for consistency - ([9fe8a5f](https://github.com/noirbizarre/git-tpl/commit/9fe8a5f5671a735b660188350be15b280c304e4b))
- **docs** Use "reference" not "revision" for the name asked for - ([120868f](https://github.com/noirbizarre/git-tpl/commit/120868f5a868ce38b2a0fc1015eed981a8809a25))
- **docs** Correct init --dry-run's repository precondition - ([da8ee21](https://github.com/noirbizarre/git-tpl/commit/da8ee21eea4eedcd3002ca832e9df169cbcd48fd))
- **docs** Drop a stray positional argument from a test.md example - ([eb15822](https://github.com/noirbizarre/git-tpl/commit/eb1582274773492ad1943b43c0cd025e63d0f82e))
- **docs** Stop claiming update never writes to the worktree - ([fa4afa1](https://github.com/noirbizarre/git-tpl/commit/fa4afa1c148ca7ecce028a5b7e26de8b1532f4b0))
- **testing**  🚨 **breaking** Expand $TEMPLATE_ROOT and answers in commands via MiniJinja templating ([#154](https://github.com/noirbizarre/git-tpl/issues/154)) - ([59b335e](https://github.com/noirbizarre/git-tpl/commit/59b335edd6a71d6b079e695279fca1d6f16e922b))

### 🔨 Refactor

- **tests** Rename JSON-envelope snapshot tests to sentences - ([0e00eaf](https://github.com/noirbizarre/git-tpl/commit/0e00eaf3b4129fb597c4b5a681ffaad059227dc9))

### 🎨 Style

- Run cargo fmt on the new Cancelled help text - ([5f76366](https://github.com/noirbizarre/git-tpl/commit/5f763667a85ce203413285e22a8d7ea3156306cd))

## [0.12.1](https://github.com/noirbizarre/git-tpl/compare/0.12.0..0.12.1) - 2026-08-30

### 🐛 Bug Fixes

- **theme** Honour FORCE_COLOR, not just CLICOLOR_FORCE ([#149](https://github.com/noirbizarre/git-tpl/issues/149)) - ([4e35e68](https://github.com/noirbizarre/git-tpl/commit/4e35e682aafcd9cd51c53f7c66c709cea75d9ca9))

## [0.12.0](https://github.com/noirbizarre/git-tpl/compare/0.11.0..0.12.0) - 2026-08-30

### 🐛 Bug Fixes

- **jj** Diagnose non-colocated Jujutsu workspaces, document compatibility ([#145](https://github.com/noirbizarre/git-tpl/issues/145)) - ([59e2c8f](https://github.com/noirbizarre/git-tpl/commit/59e2c8ffb53d50f1adb32620016e627194b7c422))
- **status**  🚨 **breaking** Rename JSON fields to match the reference/description naming convention - ([0c88996](https://github.com/noirbizarre/git-tpl/commit/0c889964b9a33bba5e9e440b1373a74bc9f03e3a))
- **testing** Stop `git tpl test`'s progress line from printing twice ([#148](https://github.com/noirbizarre/git-tpl/issues/148)) - ([675a6c2](https://github.com/noirbizarre/git-tpl/commit/675a6c28c36e286b80b1c868e8d45b1211074221))
- **testing**  🚨 **breaking** --write only records a snapshot, not a case ([#146](https://github.com/noirbizarre/git-tpl/issues/146)) - ([b54554b](https://github.com/noirbizarre/git-tpl/commit/b54554b1d2846439cf64d3961891cd707eb0bda8))
- **testing** Colour +/- lines in git tpl test's snapshot diff ([#142](https://github.com/noirbizarre/git-tpl/issues/142)) - ([2088e25](https://github.com/noirbizarre/git-tpl/commit/2088e2505e152c5c43b1618165b7508366d79f91))

### 📚 Documentation

- **config** Document tpl.testCommands - ([17644bc](https://github.com/noirbizarre/git-tpl/commit/17644bc91d89e0598670ec29c6146a69badb61da))
- **skill** Document merge --abort's aborted result - ([0d5f8c4](https://github.com/noirbizarre/git-tpl/commit/0d5f8c45f695bebdfd4e742ddb89861d588b3daa))
- **skill** Refresh the agent skill and guard against future drift ([#143](https://github.com/noirbizarre/git-tpl/issues/143)) - ([cf83e04](https://github.com/noirbizarre/git-tpl/commit/cf83e047400b4a5b76269f1de96ccac1a381fc09))

### 🧪 Tests

- **cli** Drop redundant test_ prefix from test names - ([bffc605](https://github.com/noirbizarre/git-tpl/commit/bffc605bd9ff17ddead6cf839e0d6473e425a38e))

## [0.11.0](https://github.com/noirbizarre/git-tpl/compare/0.10.0..0.11.0) - 2026-08-30

### 💫 Features

- **status** Add availableCommit alongside availableRevision - ([b8dab25](https://github.com/noirbizarre/git-tpl/commit/b8dab2518746970fd44bd0f99ca0b36aa649446e))
- **testing**  🚨 **breaking** Show live progress and colour throughout `git tpl test` ([#138](https://github.com/noirbizarre/git-tpl/issues/138)) - ([0de4b7e](https://github.com/noirbizarre/git-tpl/commit/0de4b7e3be211b38d2efcb4a7ee3d93873c1e5b5))
- **testing** Expose the resolved template's root to a case's commands ([#140](https://github.com/noirbizarre/git-tpl/issues/140)) - ([59dc1dc](https://github.com/noirbizarre/git-tpl/commit/59dc1dceb2158e3d046be1cefe12eaebc7a35a7d))
- **testing**  🚨 **breaking** Test the working tree by default, refuse a remote source ([#137](https://github.com/noirbizarre/git-tpl/issues/137)) - ([0c9416b](https://github.com/noirbizarre/git-tpl/commit/0c9416b799122ef14437d196ffe2efadb656da1b))
- **testing** Scope environment variables to a case's commands ([#133](https://github.com/noirbizarre/git-tpl/issues/133)) - ([6d6f026](https://github.com/noirbizarre/git-tpl/commit/6d6f026a0d89a78b4dc494cd74676ed495f1dadf))

### 🐛 Bug Fixes

- **data** Describe the revision, not just the commit, in "no such file" errors - ([b6a6781](https://github.com/noirbizarre/git-tpl/commit/b6a6781303bd78426fe7fa6d7752700955478cd2))
- **dist** Pass the completion shell as a positional argument ([#128](https://github.com/noirbizarre/git-tpl/issues/128)) - ([3b31c75](https://github.com/noirbizarre/git-tpl/commit/3b31c7537f505341f938715e82dbc393bcda153b))
- **report**  🚨 **breaking** Use a consistent object shape for the JSON revision field - ([36eb506](https://github.com/noirbizarre/git-tpl/commit/36eb506db95867dc582b73f90c731ada1749ece2))
- **testing**  🚨 **breaking** Validate a test case's [answers] strictly, unconditionally ([#136](https://github.com/noirbizarre/git-tpl/issues/136)) - ([aa15446](https://github.com/noirbizarre/git-tpl/commit/aa154466ffaf09aa96f725c7998328a2fe27fed1))

### 🔨 Refactor

- **testing** Rename TestError to TestingError - ([09f2649](https://github.com/noirbizarre/git-tpl/commit/09f26499a60191d2f8c5200e4ea3792dc7ea254c))

### 📚 Documentation

- **refs** Explain why TemplateIdError breaks the file-name convention - ([28ccd0f](https://github.com/noirbizarre/git-tpl/commit/28ccd0f64022601a10389de47763add0f06aa690))
- **setup** Match the update invariant's wording to AGENTS.md - ([fe2948f](https://github.com/noirbizarre/git-tpl/commit/fe2948ffb4ed5b317b264349a34912316d39eb94))
- **template** Document yaml as a supported data source format - ([6aa19d1](https://github.com/noirbizarre/git-tpl/commit/6aa19d160e943d3f6892a737807aa5a1613d7255))
- Document tpl::data::needs_project for lint and context - ([b9fe17f](https://github.com/noirbizarre/git-tpl/commit/b9fe17ffcff3d0a8c30633b1175706eff17124a5))
- Mark the recorded-answers precedence step update-only - ([56b8566](https://github.com/noirbizarre/git-tpl/commit/56b8566a263dbae20361e79b1969527bf7678d44))
- Decline `git tpl detach`, document the manual path ([#139](https://github.com/noirbizarre/git-tpl/issues/139)) - ([33ff72f](https://github.com/noirbizarre/git-tpl/commit/33ff72fb15d6c36fa6cd3678ad516e7c170ef461))

## [0.10.0](https://github.com/noirbizarre/git-tpl/compare/0.9.0..0.10.0) - 2026-08-26

### 💫 Features

- **testing**  🚨 **breaking** Replace git tpl test --trust with a per-case trust attribute ([#127](https://github.com/noirbizarre/git-tpl/issues/127)) - ([ce1e747](https://github.com/noirbizarre/git-tpl/commit/ce1e7470e98282319b542b0fad7335bf94961b9d))
- **testing** Let a test case run commands and opt explicitly into a snapshot - ([40515ec](https://github.com/noirbizarre/git-tpl/commit/40515ec08231cbad9f3ae6dee98bed9aa6028681))

### 🐛 Bug Fixes

- **cli** Refuse --ref together with --dirty instead of silently discarding --ref - ([83fd89c](https://github.com/noirbizarre/git-tpl/commit/83fd89c55cf3f1bbd7767b4ea26f527aa3542cd9))

## [0.9.0](https://github.com/noirbizarre/git-tpl/compare/0.8.1..0.9.0) - 2026-08-25

### 💫 Features

- **questions** Let a when-gated question keep its default when skipped ([#120](https://github.com/noirbizarre/git-tpl/issues/120)) - ([4e18adc](https://github.com/noirbizarre/git-tpl/commit/4e18adc7d38d8706c12c97ea29b637fe45077d93))
- **render** Let a path piece be `.` or fan out across `/` ([#118](https://github.com/noirbizarre/git-tpl/issues/118)) - ([f48ffaf](https://github.com/noirbizarre/git-tpl/commit/f48ffaf6baf209c84b227b6c4fa3944878710cd4))

### 🐛 Bug Fixes

- **lint** Report a question or computed value named after a MiniJinja builtin ([#122](https://github.com/noirbizarre/git-tpl/issues/122)) - ([dbd0aae](https://github.com/noirbizarre/git-tpl/commit/dbd0aae9b6e19da196ab43aba9a035d1c839c007))
- **testing** Stop letting .gitignore hide a --dirty snapshot's own files ([#119](https://github.com/noirbizarre/git-tpl/issues/119)) - ([55b29bf](https://github.com/noirbizarre/git-tpl/commit/55b29bf3dbe3a6fe130de8e5a849cd326abc33be))

### ⚡ Performance

- **test** Cut git subprocess spawns in the repository fixture harness - ([6a57d85](https://github.com/noirbizarre/git-tpl/commit/6a57d855604702de82766106e56a9a8c11b0ba15))

### 🔨 Refactor

- **ops** Extract merge_answers to de-duplicate the answers merge - ([d527c41](https://github.com/noirbizarre/git-tpl/commit/d527c41a265cea5d8e0340c9e9091b2c3b54bc0f))
- **template** Derive Error for ChoiceError instead of hand-rolled Display - ([729282a](https://github.com/noirbizarre/git-tpl/commit/729282aae368a3e5df0664f76a9f96d00acec025))

### 📚 Documentation

- **configuration** Document HOME's SSH-key-discovery use - ([007f6be](https://github.com/noirbizarre/git-tpl/commit/007f6be53d1dadeaf3e6082950dfecd644fb8878))
- **setup** Complete the invariants list and fix layout-tree wording drift - ([248189d](https://github.com/noirbizarre/git-tpl/commit/248189d3f31ea1c1a4a9957eb8d6ec8bf13b35c5))
- **skill** Drop version pinning from install instructions - ([7cc131d](https://github.com/noirbizarre/git-tpl/commit/7cc131df31ff733075a6262f0ba54e3bbfe3dd5c))
- **src** Stop calling a reference field a revision in doc comments - ([4fa3626](https://github.com/noirbizarre/git-tpl/commit/4fa3626c168f6bf83c57ad394bb1152cbdf836c6))
- Clarify AGENTS.md invariant 5's network-access scope - ([2344148](https://github.com/noirbizarre/git-tpl/commit/2344148ea5f26ab5e482e224b03d008e7854cac6))
- Replace the stale 0.7.0 example version with a version-agnostic placeholder - ([9576272](https://github.com/noirbizarre/git-tpl/commit/9576272be475e63a13b4b9a69c8199e94c09308f))

### 🔧 CI

- Disable windows defender real-time scanning for the test job - ([37b0951](https://github.com/noirbizarre/git-tpl/commit/37b09510c0696ba36208d0e78ef354e83d99a405))

## [0.8.1](https://github.com/noirbizarre/git-tpl/compare/0.8.0..0.8.1) - 2026-08-24

### 🐛 Bug Fixes

- **value** Keep `+`-concatenated sequences as arrays ([#112](https://github.com/noirbizarre/git-tpl/issues/112)) - ([1e4e1cb](https://github.com/noirbizarre/git-tpl/commit/1e4e1cba392afaf143c66537f2c39d43115b1f3c))

## [0.8.0](https://github.com/noirbizarre/git-tpl/compare/0.7.0..0.8.0) - 2026-08-24

### 💫 Features

- **lint** Warn on a when-gated question read outside its guard ([#106](https://github.com/noirbizarre/git-tpl/issues/106)) - ([3eb266e](https://github.com/noirbizarre/git-tpl/commit/3eb266ed17191457bf3e5c10284c4a3048be934e))
- **skill** Add an agent skill for driving git-tpl ([#104](https://github.com/noirbizarre/git-tpl/issues/104)) - ([e7f0801](https://github.com/noirbizarre/git-tpl/commit/e7f08015ba51d787711a21801d33c49de5aaffc9))
- **testing** Add `expect.lacks`, the negative partner to `expect.contains` ([#105](https://github.com/noirbizarre/git-tpl/issues/105)) - ([c125b3b](https://github.com/noirbizarre/git-tpl/commit/c125b3b19a63dc4d8ac4ae7925378d112e6d9de4))
- **update** Discover and apply template migrations ([#108](https://github.com/noirbizarre/git-tpl/issues/108)) - ([1803298](https://github.com/noirbizarre/git-tpl/commit/1803298385f93868f54afa8706a27e503c21528b))

### 🐛 Bug Fixes

- **answers** Enforce --strict-answers on init, update, context, diff and show - ([7746fbb](https://github.com/noirbizarre/git-tpl/commit/7746fbb87963e3a43ee3d90e5bd8b2bfdec2bf5c))
- **update** Stop claiming a new question caused every answers-file change - ([765454d](https://github.com/noirbizarre/git-tpl/commit/765454dc00a83c60be3fbb7800d77dff0320e1a4))

### 🔨 Refactor

- **backport** Rename report()/payload() to print_text()/json() - ([5984de3](https://github.com/noirbizarre/git-tpl/commit/5984de3ccb411586d318de6f586b0d4998f34c50))
- **lint** Rename report() to print_text() for naming consistency - ([93ff33d](https://github.com/noirbizarre/git-tpl/commit/93ff33d5268042057449af5572f9f43b11d3dc86))
- **provenance**  🚨 **breaking** Rename commit field to revision - ([650b5be](https://github.com/noirbizarre/git-tpl/commit/650b5beb45928700ad0f9c634fd3ed760ce98e50))

### 📚 Documentation

- **data** Pin down why the remote agent has no retry setting - ([d4a44b0](https://github.com/noirbizarre/git-tpl/commit/d4a44b031728f976d518d8170e3529977107e966))
- **skill** Simplify agent skill installation to two global paths ([#107](https://github.com/noirbizarre/git-tpl/issues/107)) - ([6d1b4a3](https://github.com/noirbizarre/git-tpl/commit/6d1b4a38ceeb94fbc741b6d02bd07af8f7627831))
- **templates** Document the migrations/ directory in the layout tree - ([f38f7f0](https://github.com/noirbizarre/git-tpl/commit/f38f7f0ba86561d729df86457d8b300cb99d1424))
- Clarify when an ops/ mechanism needs its own error type - ([06d8318](https://github.com/noirbizarre/git-tpl/commit/06d8318edb542460d9f3c6a4866c6517234ef4ab))
- Correct environment variable count from five to six - ([623ec18](https://github.com/noirbizarre/git-tpl/commit/623ec18ceaf0a243792d1f24f67f24ebfe3aa16f))
- Bump stale 0.6.0 examples to the current 0.7.0 release - ([3adb0d7](https://github.com/noirbizarre/git-tpl/commit/3adb0d78e22d667f8237f70d6659572a609206f2))
- Add migration.rs to the src/ layout trees - ([48ed046](https://github.com/noirbizarre/git-tpl/commit/48ed046324f57581dad969626850ce2cdf681e7e))
- Rewrap to semantic line breaks capped at 120 characters ([#109](https://github.com/noirbizarre/git-tpl/issues/109)) - ([f29e810](https://github.com/noirbizarre/git-tpl/commit/f29e81075cef195edbe633c32d3fb5d44db8e6ef))

### 🧪 Tests

- Adopt std::assert_matches! for structural assertions - ([16866ea](https://github.com/noirbizarre/git-tpl/commit/16866ea7dc757891cc339cc67d46026d1b22d7b4))

### 🏗️ Build

- **deps** Replace serde_norway with noyalib for YAML parsing ([#103](https://github.com/noirbizarre/git-tpl/issues/103)) - ([3981d93](https://github.com/noirbizarre/git-tpl/commit/3981d93fc092fc7d9c4bd41db2f9a688008f6bb2))

### 🧹 Chores

- Raise the MSRV to Rust 1.96 - ([80dde48](https://github.com/noirbizarre/git-tpl/commit/80dde482ab3f4d6d98d7d89c1be526560d1a9d4b))

## [0.7.0](https://github.com/noirbizarre/git-tpl/compare/0.6.0..0.7.0) - 2026-08-19

### 💫 Features

- **backport** `git tpl backport -p` — interactive hunk selection ([#78](https://github.com/noirbizarre/git-tpl/issues/78)) - ([f3e5620](https://github.com/noirbizarre/git-tpl/commit/f3e56205fea8192fbd52190d2dc9fe138096db52))
- **backport** Un-substitute changed regions - ([4b0ada0](https://github.com/noirbizarre/git-tpl/commit/4b0ada07f6a481571f8f90d9779e82cfdf0f8962))
- **init** Accept an optional destination directory ([#97](https://github.com/noirbizarre/git-tpl/issues/97)) - ([c35e59c](https://github.com/noirbizarre/git-tpl/commit/c35e59c67b7c0dda9fa56452bc3b7356b03cca7b))
- **init** Commit the attachment in the merge commit - ([8038d48](https://github.com/noirbizarre/git-tpl/commit/8038d48c5661eafbe4715ffc3d1e745f606fd7c4))
- **template** Accept a literal value in [computed] ([#92](https://github.com/noirbizarre/git-tpl/issues/92)) - ([601adf8](https://github.com/noirbizarre/git-tpl/commit/601adf887289656d9418d13b08cc8545b4bc6c53))
- **update** Warn when no rendered ref exists locally - ([ec9a4b6](https://github.com/noirbizarre/git-tpl/commit/ec9a4b68aa1e06ef521552c0a15e25b688660c04))

### 🐛 Bug Fixes

- **backport** Describe the revision through describe_revision - ([8017fd9](https://github.com/noirbizarre/git-tpl/commit/8017fd9c12cdb6916d72ce0ac1e3e4a52f29803d))
- **lint** Recognise raw blocks with trailing whitespace control ([#98](https://github.com/noirbizarre/git-tpl/issues/98)) - ([d14ffdd](https://github.com/noirbizarre/git-tpl/commit/d14ffddbd866b1808f75ed7c347ede672538d2a5))
- **lint** Report a binding that shadows a question or computed name ([#94](https://github.com/noirbizarre/git-tpl/issues/94)) - ([725b819](https://github.com/noirbizarre/git-tpl/commit/725b819e119ec5c3682d31d20b42ae69606e928f))
- **lint** Warn on a top-level manifest key absorbed by a table ([#93](https://github.com/noirbizarre/git-tpl/issues/93)) - ([d2fb940](https://github.com/noirbizarre/git-tpl/commit/d2fb9409c4131541e284d4686e412dbcfa994c10))
- **render** Report output write failures as tpl::ops::write_failed - ([38fdd6c](https://github.com/noirbizarre/git-tpl/commit/38fdd6c7a06bdcc29a7a579e79975c4da6c47356))
- **resolve** Only report ignored paths a render reads ([#91](https://github.com/noirbizarre/git-tpl/issues/91)) - ([e309963](https://github.com/noirbizarre/git-tpl/commit/e3099631887f7ff78d76fffd6b548dce8e78797b))
- **show** Route the stdout write failure through Reporter - ([a485d77](https://github.com/noirbizarre/git-tpl/commit/a485d773d626dc39ab60cbc3add1f9c81a1c8ba1))

### 🔨 Refactor

- **backport** Map changes through diff ops rather than a change stream - ([67a1c7e](https://github.com/noirbizarre/git-tpl/commit/67a1c7e3452649a8a54f032ecd43718b5bfd970b))
- **cli**  🚨 **breaking** Remove the deprecated status --format ([#90](https://github.com/noirbizarre/git-tpl/issues/90)) - ([c92ae56](https://github.com/noirbizarre/git-tpl/commit/c92ae567ada93923e79702080a1bc645fa7d8155))
- **ops** Materialise a rendered tree in one place - ([537a8dc](https://github.com/noirbizarre/git-tpl/commit/537a8dc50d85e95e110f8e263560defca7e1b9fd))

### 📚 Documentation

- **adr** Use one status format - ([a6a5513](https://github.com/noirbizarre/git-tpl/commit/a6a551339006d919bb87ce898a1588b993cc79b2))
- **answers** Move the --strict-answers paragraph to its warning - ([d32413e](https://github.com/noirbizarre/git-tpl/commit/d32413e6244747dc2c957128a53a77c82b425725))
- **data** Count the pinned items correctly - ([b00043c](https://github.com/noirbizarre/git-tpl/commit/b00043c098c7ad0c170ee3612d59c4ac3c46ab3c))
- **determinism** Qualify the no-runtime-context claim - ([d992164](https://github.com/noirbizarre/git-tpl/commit/d9921648c3a91c38130a720fcf76e0aa04264ea3))
- **json** Document the missing payload keys and dry-run shapes - ([40f4c6e](https://github.com/noirbizarre/git-tpl/commit/40f4c6e4df3f9c4725faacd24c4b030b8540363e))
- **json** Correct the universality and flat claims - ([26b72b4](https://github.com/noirbizarre/git-tpl/commit/26b72b47d398a5544506f7185bc93da76230aa9a))
- **quickstart** Match the transcript to the example template - ([3b22e1d](https://github.com/noirbizarre/git-tpl/commit/3b22e1d1ab6175e00776298fa42ad69734059b97))
- **render** Say that a dirty render honours .gitignore - ([4eca750](https://github.com/noirbizarre/git-tpl/commit/4eca750815af98f4cccf0d5766be5e750440dcc9))
- **setup** Restore the missing modules in the layout - ([75a71ae](https://github.com/noirbizarre/git-tpl/commit/75a71aead580b58032d796eac68bc1fbf4f0ab91))
- **templates** Add the missing as binding to the import example ([#95](https://github.com/noirbizarre/git-tpl/issues/95)) - ([0ba15ab](https://github.com/noirbizarre/git-tpl/commit/0ba15ab6911504a7b2e1a6b936975ec69730394f))
- Fix anchors pointing into usage/lint.md ([#96](https://github.com/noirbizarre/git-tpl/issues/96)) - ([6d3c1f8](https://github.com/noirbizarre/git-tpl/commit/6d3c1f877abdde1d30403d47e1e26769d814c613))
- Qualify the --json universality claim - ([21e692e](https://github.com/noirbizarre/git-tpl/commit/21e692e112ffcc934475bdb003d9441a1590ff7d))
- Document the XDG fallbacks and the colour environment - ([1b16596](https://github.com/noirbizarre/git-tpl/commit/1b165963f06ae2a7c7931c9b6a1cf1e45e81fa51))
- Document --strict-answers on init and update - ([bbde130](https://github.com/noirbizarre/git-tpl/commit/bbde130456d72f255d599e2a9a4767aae34d5c48))
- Point the front doors at all five install methods - ([7bec72c](https://github.com/noirbizarre/git-tpl/commit/7bec72c3ecd4def148ccda602a490d843a99e38d))
- Give --format json a single removal deadline - ([6f1407d](https://github.com/noirbizarre/git-tpl/commit/6f1407dc729d4d783a92bc6064d36142ebb7de07))
- Refresh the versions in examples to 0.6.0 - ([f59cf3a](https://github.com/noirbizarre/git-tpl/commit/f59cf3a65889ca1cb235ada05490ff77b9c9c2b9))
- Describe src/ops as the directory it is - ([9160308](https://github.com/noirbizarre/git-tpl/commit/91603084a29943989cd4834b2dc47cd2664bd0c4))

### 🧪 Tests

- **backport** Cover the un-substitution paths a terminal was hiding - ([44f73a6](https://github.com/noirbizarre/git-tpl/commit/44f73a65830ad04cc88cc647d97ba53b88f6bc01))

## [0.6.0](https://github.com/noirbizarre/git-tpl/compare/0.5.1..0.6.0) - 2026-08-17

### 💫 Features

- **cli** `git tpl backport` — emit a patch for the upstream template - ([e47aa75](https://github.com/noirbizarre/git-tpl/commit/e47aa75805bdd689c54d547a22466f06057a7307))
- **commands** Report gitignore-skipped paths from every dirty command - ([6381f2c](https://github.com/noirbizarre/git-tpl/commit/6381f2cd18e4a0d99cd15ca681e4ed4e909124bb))
- **data** Git-hosted data sources (source + ref + path) ([#59](https://github.com/noirbizarre/git-tpl/issues/59)) - ([32cdf38](https://github.com/noirbizarre/git-tpl/commit/32cdf3812ea6e25540c0c5ae80625b13d0b8314e))
- **questions** Derive a prompt seed from the repository ([#70](https://github.com/noirbizarre/git-tpl/issues/70)) - ([500c96b](https://github.com/noirbizarre/git-tpl/commit/500c96bbabc3c51a639295e3d1659777f33178a4))
- **render** Carry the template source path on a rendered file - ([239ce32](https://github.com/noirbizarre/git-tpl/commit/239ce32826c020d75adddc805bfb696e95313272))
- **template** A template may address the user and declare git remotes - ([41ab169](https://github.com/noirbizarre/git-tpl/commit/41ab1694fd7b27e4250e8365fc800b82037b4127))

### 🐛 Bug Fixes

- **cli** A mode-only difference is not a change to backport - ([52002dc](https://github.com/noirbizarre/git-tpl/commit/52002dca0dacdf8aa70c908ca13c59aab0528381))
- **cli** Spell the backport apply hint with forward slashes on Windows - ([a7ab3b0](https://github.com/noirbizarre/git-tpl/commit/a7ab3b000553c6a2807dd5b4167e4a7b8367d7f0))

### 🔨 Refactor

- **answers** Declare unknown_key in its own module - ([e3638ff](https://github.com/noirbizarre/git-tpl/commit/e3638fff522475c29d8724c3df146235445f5962))
- **commands** Session delegates output to Reporter - ([843b81b](https://github.com/noirbizarre/git-tpl/commit/843b81bc4d2d82954b22265ae7b94247aa7dfa3d))
- **config** One XDG config-home rule - ([566c5d2](https://github.com/noirbizarre/git-tpl/commit/566c5d2157de8aac2ccac87a5ab956b9a6d898a8))
- **git** Resolve_revision takes a reference, not a revision - ([d2508c5](https://github.com/noirbizarre/git-tpl/commit/d2508c56b6959958343fc279984da454d547ca69))
- **ops** Add ops::lint and ops::questions - ([6f845ad](https://github.com/noirbizarre/git-tpl/commit/6f845adcd7df97dc9608686598149b6f44efbfd7))
- **ops** Name describe_revision output revision_description - ([5190066](https://github.com/noirbizarre/git-tpl/commit/5190066521a8c272672e2a12e48f3b126ac944f9))
- **theme** Add transition() for the A → B line - ([a107bdf](https://github.com/noirbizarre/git-tpl/commit/a107bdf54da4a65626711904ac642ad0c719812d))

### 📚 Documentation

- **adr** ADR-020 — backport emits a patch, and proves it by re-rendering - ([25f4bf7](https://github.com/noirbizarre/git-tpl/commit/25f4bf79cff852976a031f7952af240263077959))
- **adr** Decline post-render tasks, and state what replaces them - ([40f9ddb](https://github.com/noirbizarre/git-tpl/commit/40f9ddb9bf6a29407955af4763b6dd7e26624457))
- **cli** Document `git tpl backport` and the loop it closes - ([6abe181](https://github.com/noirbizarre/git-tpl/commit/6abe181c5fed77628ecaa2bafa0a55c461e9dc01))
- **data** Link the git source's trust note to the page that exists ([#69](https://github.com/noirbizarre/git-tpl/issues/69)) - ([5e698b9](https://github.com/noirbizarre/git-tpl/commit/5e698b972f61d46a56930ab115fb22238cd096d7))
- **diagnostics** Template.toml does not reject unknown keys - ([ec3d23b](https://github.com/noirbizarre/git-tpl/commit/ec3d23b7c6bf391e9c537c2ffc5fc4a6a7329c1d))
- **init** Document --force - ([822eacb](https://github.com/noirbizarre/git-tpl/commit/822eacba8d71a4215709003f708d2b2ec1220267))
- **lint** Add an options table - ([bb736ed](https://github.com/noirbizarre/git-tpl/commit/bb736edb68cdfc5e544cee039c257375c11e75fd))
- **readme** Fix the underlined spaces around the header badges ([#72](https://github.com/noirbizarre/git-tpl/issues/72)) - ([24262a8](https://github.com/noirbizarre/git-tpl/commit/24262a82f0c16866d330fe9f448cb5d0880de645))
- **show** Document --dirty and the answer flags - ([40958eb](https://github.com/noirbizarre/git-tpl/commit/40958eba810091d510d348097680b8786523aa98))
- **status** Lead with --json, and document --dirty - ([dc4e2e3](https://github.com/noirbizarre/git-tpl/commit/dc4e2e351ae8be295d3eccd0003be6b9a27a0e22))
- **templates** Correct the manifest schema - ([3e33a57](https://github.com/noirbizarre/git-tpl/commit/3e33a5788a30381ee28830d78dd80d9c4cf7d347))
- **test** Drop the nonexistent context --partials flag - ([9fc9e64](https://github.com/noirbizarre/git-tpl/commit/9fc9e6447506f93f0e74d58afb95e6a012ea91fd))
- **trust** Trust gates a git source's clone too - ([a428df0](https://github.com/noirbizarre/git-tpl/commit/a428df006034f75e80ea6fe4044c3f2d2e02401d))
- Fix stale keys, versions, counts and missing options - ([3b30275](https://github.com/noirbizarre/git-tpl/commit/3b302756c5d707649843c9b8cfb218e29df512e2))

### 🧪 Tests

- **cli** Redact the version from the backport snapshots ([#71](https://github.com/noirbizarre/git-tpl/issues/71)) - ([40ed77d](https://github.com/noirbizarre/git-tpl/commit/40ed77d6e29f844403c349c577538aca674205dc))
- **cli** Pin line endings for the backport clone before it checks out - ([d9345d8](https://github.com/noirbizarre/git-tpl/commit/d9345d8f89d6c67180a26d99894e88633e6a92cd))
- **cli** Pin the backport transcripts, and redact the mailbox date - ([3fdf701](https://github.com/noirbizarre/git-tpl/commit/3fdf7017ba621765f21b94c27b109368e28df885))
- **cli** Snapshot the documented CLI output ([#62](https://github.com/noirbizarre/git-tpl/issues/62)) - ([b777c49](https://github.com/noirbizarre/git-tpl/commit/b777c494751edc797a35a5dfa3b6276461126fbb))
- **render** Pin the executable-bit behaviour on every platform ([#61](https://github.com/noirbizarre/git-tpl/issues/61)) - ([313d6cd](https://github.com/noirbizarre/git-tpl/commit/313d6cd19f6308609e6ed6b1e96684fd8e9217f9))

### 🎨 Style

- Apply rustfmt after the Reporter and ops refactors - ([6af94d5](https://github.com/noirbizarre/git-tpl/commit/6af94d5c1bedead788829d68d0cb87f53ac821e8))

## [0.5.1](https://github.com/noirbizarre/git-tpl/compare/0.5.0..0.5.1) - 2026-08-16

### 🐛 Bug Fixes

- **cli** A --json payload for every command that had none ([#57](https://github.com/noirbizarre/git-tpl/issues/57)) - ([2b015e2](https://github.com/noirbizarre/git-tpl/commit/2b015e294dbe8f4388910787b1220820118ecc67))
- **git** Tell a full disk from an unreachable remote ([#54](https://github.com/noirbizarre/git-tpl/issues/54)) - ([ddf2f33](https://github.com/noirbizarre/git-tpl/commit/ddf2f33dd69d77883992a31579e9842cb4b758a9))
- **git** Honour .gitignore negations over global ignore rules in --dirty ([#55](https://github.com/noirbizarre/git-tpl/issues/55)) - ([3dc18fd](https://github.com/noirbizarre/git-tpl/commit/3dc18fdec4e244ce3bffb057fb92288d29367633))

### 🔧 CI

- **release** A build-only dispatch, so this workflow can be tested - ([2883af1](https://github.com/noirbizarre/git-tpl/commit/2883af1f8df8c95259e5b46f81c7b9c8f2e46d7e))
- **release** Generate the man pages and completions in each build leg - ([c975efe](https://github.com/noirbizarre/git-tpl/commit/c975efe053312bb95135a18796958a6f051a077e))
- **ship** Tidy up the Ship PR description ([#58](https://github.com/noirbizarre/git-tpl/issues/58)) - ([3f0eec4](https://github.com/noirbizarre/git-tpl/commit/3f0eec46ac24b568744d67eb302db1298eb313bb))

## [0.5.0](https://github.com/noirbizarre/git-tpl/compare/0.4.0..0.5.0) - 2026-08-16

### 💫 Features

- **artwork** A wordmark logo, so the social preview renders the same twice ([#50](https://github.com/noirbizarre/git-tpl/issues/50)) - ([6595b0f](https://github.com/noirbizarre/git-tpl/commit/6595b0f2ea409fecac59c85783355d0d5f65d4dd))
- **cli** `git tpl test` — a test runner for templates - ([f707200](https://github.com/noirbizarre/git-tpl/commit/f7072003bdd10069999e978bc4244d4af0629c89))
- **cli** Make git tpl --help work, with a man page and shell completions ([#44](https://github.com/noirbizarre/git-tpl/issues/44)) - ([31597bb](https://github.com/noirbizarre/git-tpl/commit/31597bb331fdb0c620eebc6e536cc0edf5f8a326))
- **lint** --deny and --allow, by code or by severity ([#48](https://github.com/noirbizarre/git-tpl/issues/48)) - ([d6c6458](https://github.com/noirbizarre/git-tpl/commit/d6c64585eaac4f3d9acb63f2380b04506c1ea2cd))

### 🐛 Bug Fixes

- **git** Restore the https and ssh transports, so a remote can be reached ([#47](https://github.com/noirbizarre/git-tpl/issues/47)) - ([1f32914](https://github.com/noirbizarre/git-tpl/commit/1f329141464522518fbe2f490187dfbdac54c47d))

### 🔨 Refactor

- **ops** Resolve a template once for many renderings - ([353e5dd](https://github.com/noirbizarre/git-tpl/commit/353e5dd15e7ff35f0108c9a0fa8db46138abf1fc))

### 🧪 Tests

- **testing** Cover the paths a broken case or a corrupted snapshot takes - ([3bc5f22](https://github.com/noirbizarre/git-tpl/commit/3bc5f2279f7d35db2e3e1a0670070ab8b1246b74))

## [0.4.0](https://github.com/noirbizarre/git-tpl/compare/0.3.0..0.4.0) - 2026-08-16

### 💫 Features

- **cli** Add --strict-answers, --exit-code and init --force - ([b6d0149](https://github.com/noirbizarre/git-tpl/commit/b6d0149c3ffa85da73e2344fffb0ce6238f43f76))
- **cli** Preview an uncommitted template with --dirty on diff, show and status - ([dbff20e](https://github.com/noirbizarre/git-tpl/commit/dbff20e3e7c106637a846c22e908b04ed1311afe))
- **cli**  🚨 **breaking** Emit machine-readable JSON, including on failure - ([1283e54](https://github.com/noirbizarre/git-tpl/commit/1283e545422eda3c7ecbd7fd3ba32c606c464a67))
- **commands** Add git tpl context to show what a template sees - ([09f2fd8](https://github.com/noirbizarre/git-tpl/commit/09f2fd8a627c79c5ec0ce504f283a02b1581ec1b))
- **commands** Add git tpl questions for the answer schema - ([2569dd0](https://github.com/noirbizarre/git-tpl/commit/2569dd08c7a6f2b83a22ad6ea8ab492e4fa722e3))
- **commands** Add git tpl lint for the checks rendering cannot make - ([807ad8f](https://github.com/noirbizarre/git-tpl/commit/807ad8fe82062260dcf203298b83906a5eeed3a1))
- **commands** Add git tpl render for a project-free rendering - ([1ff2e30](https://github.com/noirbizarre/git-tpl/commit/1ff2e302dbb881c88b8144592272b1caa56a7113))
- **commands** Add git tpl show for reading one path from the rendered ref ([#10](https://github.com/noirbizarre/git-tpl/issues/10)) - ([9e7d66d](https://github.com/noirbizarre/git-tpl/commit/9e7d66d96a0f44be95efc42b40cf1de888ff43b5))
- **diff** Count lines in --stat ([#12](https://github.com/noirbizarre/git-tpl/issues/12)) - ([8ba290b](https://github.com/noirbizarre/git-tpl/commit/8ba290b77e9c2fd0b2ba0b939bf64413cd8e8f7e))
- **dist** AUR packages `git-tpl-bin` and `git-tpl` ([#43](https://github.com/noirbizarre/git-tpl/issues/43)) - ([0b83dc6](https://github.com/noirbizarre/git-tpl/commit/0b83dc6f11b8616dfb7233db7e9d5ae7a165109c))
- **dist** Homebrew tap noirbizarre/homebrew-tap ([#38](https://github.com/noirbizarre/git-tpl/issues/38)) - ([d04aa1c](https://github.com/noirbizarre/git-tpl/commit/d04aa1c053844bf8b43a7e7c8d7d4d0060d872cf))
- **eval** Close the undefined-name asymmetry between manifests and files - ([61ae117](https://github.com/noirbizarre/git-tpl/commit/61ae1176e5cb571e032d3310e6bdd6251577b0a8))
- **ops** Render to bytes without a project - ([94dd5cf](https://github.com/noirbizarre/git-tpl/commit/94dd5cf4169e7bfb5ca8faee3724cebdce2f66f4))

### 🐛 Bug Fixes

- **diff** Preview the merge instead of diffing the trees - ([febbc37](https://github.com/noirbizarre/git-tpl/commit/febbc37504b6daadbd20ed0c0e62044873d76660))
- **questions** The text listing reports a value type where the schema means the declared kind ([#16](https://github.com/noirbizarre/git-tpl/issues/16)) - ([9be9e74](https://github.com/noirbizarre/git-tpl/commit/9be9e743f067b22950b9cca2946b51f6e87d7768))
- **render** Explain what .gitignore removed, and make --dry-run mean one thing - ([9ddd798](https://github.com/noirbizarre/git-tpl/commit/9ddd798f8e70b9d16fca37ba722bb2044f97642a))

### 📚 Documentation

- **diff** Document --exit-code and --dirty ([#42](https://github.com/noirbizarre/git-tpl/issues/42)) - ([4d16624](https://github.com/noirbizarre/git-tpl/commit/4d1662412a9673e9368bca8400b72129beafadef))
- Replace PLAN.md with the issue tracker and a roadmap page ([#36](https://github.com/noirbizarre/git-tpl/issues/36)) - ([de94982](https://github.com/noirbizarre/git-tpl/commit/de94982a619799b2a3480140aedbba63f116efb4))
- Document the git-tpl GitHub topic for template discovery - ([5b64bf8](https://github.com/noirbizarre/git-tpl/commit/5b64bf8c6aa11509860b0263b79a31a12451b627))

### 🧪 Tests

- **eval** A computed sequence and a computed table keep their type through evaluate() ([#39](https://github.com/noirbizarre/git-tpl/issues/39)) - ([07dbe5e](https://github.com/noirbizarre/git-tpl/commit/07dbe5e4b9fa3199cb8ab45188e411220b374c6c))
- Detach the harness from the ambient Git environment ([#17](https://github.com/noirbizarre/git-tpl/issues/17)) - ([c77dd2a](https://github.com/noirbizarre/git-tpl/commit/c77dd2a5435b82f98934b8da9088eb1942e87e77))

### 🏗️ Build

- **release**  🚨 **breaking** Publish .tar.gz archives containing a plain git-tpl ([#37](https://github.com/noirbizarre/git-tpl/issues/37)) - ([05315b6](https://github.com/noirbizarre/git-tpl/commit/05315b60b742e4a10c5c7f6d064b0f8a09cb0edd))

## [0.3.0](https://github.com/noirbizarre/git-tpl/compare/0.2.0..0.3.0) - 2026-08-15

### 💫 Features

- **questions** Validate string answers with a pattern - ([ce13a49](https://github.com/noirbizarre/git-tpl/commit/ce13a4916f8310d63df610d4697a55758a15c1ae))
- **render** Share macros with {% import %} and {% include %} - ([e04ad3c](https://github.com/noirbizarre/git-tpl/commit/e04ad3c042d2de07a72db830b2cfdb75bb8c24a2))
- **userconfig** Authorise templates from a [trust] list - ([3b1fbcb](https://github.com/noirbizarre/git-tpl/commit/3b1fbcbcfc7996c7d8989b3665cf2237f224ed76))
- **userconfig** Expand [shortcuts] in a template URL - ([e609588](https://github.com/noirbizarre/git-tpl/commit/e609588ab3b173741419a2b799cc6cc1e0ab6462))
- **userconfig** Seed prompts from [defaults] - ([72dbae4](https://github.com/noirbizarre/git-tpl/commit/72dbae4c3af0049ab513fd80bf38be35fb1f78ca))
- **userconfig**  🚨 **breaking** Read ~/.config/git-tpl/config.toml - ([b868a09](https://github.com/noirbizarre/git-tpl/commit/b868a0965453ca926a9e9bf4c24f408f2de51720))

### 🐛 Bug Fixes

- **cli** Describe every revision the same way - ([f1bf503](https://github.com/noirbizarre/git-tpl/commit/f1bf5034424114cb7d98619d0e7ac653e0cb3414))
- **graph** Name the unknown reference in the help - ([a04ece7](https://github.com/noirbizarre/git-tpl/commit/a04ece7a3a45113dc621c2ae6e6c100a5092d7b6))

### 🔨 Refactor

- **commands** Remove the small divergences in the command layer - ([3f59b5a](https://github.com/noirbizarre/git-tpl/commit/3f59b5ae3d7f387f2293f0c884784ca4ec727ac1))
- **commands** Rename Context to Session - ([89424f2](https://github.com/noirbizarre/git-tpl/commit/89424f240a8b7f9dd33ed8ef80622fdc87ce056b))
- **data** Carry SourceKind through the error path - ([5a7505e](https://github.com/noirbizarre/git-tpl/commit/5a7505e0d2bdd77931ed232ef8ba09351ba8d1b3))
- **errors** Drop the duplicate variants for two conditions - ([c8fd61c](https://github.com/noirbizarre/git-tpl/commit/c8fd61cb7f4c6bf776e81afc0bf25c855745a535))
- **git** Keep the GitBackend boundary above src/git/ - ([135b0f3](https://github.com/noirbizarre/git-tpl/commit/135b0f3946aa61a05006413a67b1eda3fb4cf3ef))
- **gitconfig** One shape for preference overrides - ([a2a72bd](https://github.com/noirbizarre/git-tpl/commit/a2a72bda09eced466772a6af89d11b9bea21c384))
- **update** Use the shared answering and trust helpers in the dry run - ([0e54fd8](https://github.com/noirbizarre/git-tpl/commit/0e54fd86cd6955debe504d4491210219b3886c34))
- Reconcile the documentation and the code ([#7](https://github.com/noirbizarre/git-tpl/issues/7)) - ([290e05f](https://github.com/noirbizarre/git-tpl/commit/290e05fa1cb404bd955f429b9c6ff7ec666c7aa0))
- Never name a String `revision` - ([8fc79de](https://github.com/noirbizarre/git-tpl/commit/8fc79dea60c20404ab15e2f2865a8ff1c5a8bc25))

### 📚 Documentation

- **data** Remote sources take YAML too - ([84ab02d](https://github.com/noirbizarre/git-tpl/commit/84ab02de9aff65c8c10fe52553d24390048edafe))
- **determinism** Checksum pinning exists - ([713df97](https://github.com/noirbizarre/git-tpl/commit/713df9707de452470ea7e42a8e9c1df2a62e7c48))
- **diff** Say that the diff covers the whole tree - ([328f15f](https://github.com/noirbizarre/git-tpl/commit/328f15f1a57fc6b4d295d4291c0ff7cbcb11e5f3))
- **quickstart** Make the conditional path actually conditional - ([1a96d62](https://github.com/noirbizarre/git-tpl/commit/1a96d62210361707faeb488eb7abe7894ccafa15))
- **releasing** Match what cliff.toml actually sets - ([3d757a2](https://github.com/noirbizarre/git-tpl/commit/3d757a213a45262da84acf474df76a8073fff21b))
- Correct the ADR index URL - ([db3aa47](https://github.com/noirbizarre/git-tpl/commit/db3aa47c3f7d281559070b31ce15c0c53304793c))
- Regenerate the transcripts from real runs - ([5ab40f4](https://github.com/noirbizarre/git-tpl/commit/5ab40f4c24b4e882e4bc0dd8b88b6519a26e4890))
- One accurate description of the src/ tree - ([5935cb2](https://github.com/noirbizarre/git-tpl/commit/5935cb2deba00e65c88ec97dd8d01bb81dc12ca7))
- Drop the flags that do not exist, add the ones that do - ([7a45ac2](https://github.com/noirbizarre/git-tpl/commit/7a45ac23fa8be996d002aa93bf31624aae10762a))
- Use one derived template id in every example - ([0d4be94](https://github.com/noirbizarre/git-tpl/commit/0d4be9424a7b818b7e3cf8d7cdd19d77252289ee))

### 🧪 Tests

- Pin test repositories to LF line endings - ([3384d04](https://github.com/noirbizarre/git-tpl/commit/3384d04940668cfeb4db4a6ae5ba9af53e2458e9))
- Name tests as sentences, and share the one duplicated helper - ([72186d9](https://github.com/noirbizarre/git-tpl/commit/72186d90bf8197c1628c9f740239127d35bc5813))

### 🔧 CI

- Assert on `git tpl status` output without its exit status - ([8b2f648](https://github.com/noirbizarre/git-tpl/commit/8b2f648de81521e165becfa89d0df3ebfd49c9c2))
- Fail the job when a Windows step fails - ([9e027ac](https://github.com/noirbizarre/git-tpl/commit/9e027accf20cf03596edfddffee8d92a75789aa1))

## [0.2.0](https://github.com/noirbizarre/git-tpl/compare/0.1.0..0.2.0) - 2026-08-14

### 💫 Features

- **cli** Read answers from a file - ([eb39096](https://github.com/noirbizarre/git-tpl/commit/eb3909636502b43d3c4eb469dc0ee88e4663cd8d))
- **data** Fetch remote data sources - ([6068e8b](https://github.com/noirbizarre/git-tpl/commit/6068e8b85f55c8fc58ddd51175543490b310c2b7))
- **data** Accept YAML data sources - ([d3052df](https://github.com/noirbizarre/git-tpl/commit/d3052df6249eedf90150e5d0eef1616044e39974))
- **questions** Seed a prompt default from Git configuration - ([d038e02](https://github.com/noirbizarre/git-tpl/commit/d038e028a6367326d87d7478f274c2f3724e82c7))
- **questions**  🚨 **breaking** Give choices a label, a help line and a filter - ([f34dc7d](https://github.com/noirbizarre/git-tpl/commit/f34dc7d6effe2d3cc78f8a1dd483fb0a2a6287b6))
- **templates** Add the slugify filter - ([5c3e415](https://github.com/noirbizarre/git-tpl/commit/5c3e415d1c50d21674e75f3b1665e06e0031c29c))

### 🐛 Bug Fixes

- **tests** Clear the inherited non-blocking flag on accepted sockets - ([b9497da](https://github.com/noirbizarre/git-tpl/commit/b9497da3b6572ed398b5b10b254f6f42996af6e5))

### 📚 Documentation

- **init** Document attaching a template to an existing project - ([5ff87b5](https://github.com/noirbizarre/git-tpl/commit/5ff87b500fbbaaa4c7f02e78fb15c2ccb60cce7f))
- **install** Document installing with mise - ([abb23ae](https://github.com/noirbizarre/git-tpl/commit/abb23ae8e9f41b14281045f5aca29573f0590ca7))
- **plan** Packaging, user configuration, template testing and inheritance - ([f128c27](https://github.com/noirbizarre/git-tpl/commit/f128c27b6efb930a8a9494dfa7861109c03a29bb))
- **plan** Record what migrating a real template needs - ([3ae1910](https://github.com/noirbizarre/git-tpl/commit/3ae1910892da1ba3daa6d1b9eed11f1cf65ef69a))

### 🏗️ Build

- **deps** Bump git2 from 0.20.4 to 0.21.0 ([#3](https://github.com/noirbizarre/git-tpl/issues/3)) - ([b9006b5](https://github.com/noirbizarre/git-tpl/commit/b9006b587e415a53ac421c163a0628709ea3f869))
- **deps** Bump sha2 from 0.10.9 to 0.11.0 ([#2](https://github.com/noirbizarre/git-tpl/issues/2)) - ([d5b0614](https://github.com/noirbizarre/git-tpl/commit/d5b061478d2e1f5d01b309ba1fa783ba8423b053))
- **deps** Bump toml from 0.9.12+spec-1.1.0 to 1.1.4+spec-1.1.0 ([#1](https://github.com/noirbizarre/git-tpl/issues/1)) - ([9ab2091](https://github.com/noirbizarre/git-tpl/commit/9ab20910025110c3fa4fbf9adf649222f3c8a7e0))

### 🔧 CI

- **git-cliff** Bump minor on breaking change until 1.0 - ([d00c4fb](https://github.com/noirbizarre/git-tpl/commit/d00c4fbe035ebbe24c740cefa229b9afc54a47cb))
- Publish to crates.io with Trusted Publishing - ([bc5ca59](https://github.com/noirbizarre/git-tpl/commit/bc5ca59b44d7e44fb927b7040c98a2b5e6782791))

## 0.1.0 - 2026-08-14

### 💫 Features

- Render templates into Git refs - ([2e69ca9](https://github.com/noirbizarre/git-tpl/commit/2e69ca929186ddd0106ff58162e9b1fd50ae9049))

### 🐛 Bug Fixes

- Track mise.toml, which a global gitignore had silently dropped - ([47b9404](https://github.com/noirbizarre/git-tpl/commit/47b94046e558046b0939590e33c89eea024a9e86))
- Point every repository reference at noirbizarre/git-tpl - ([b277284](https://github.com/noirbizarre/git-tpl/commit/b2772845ebfa9d38c3c0d2b30064d69160931b8b))

### 📚 Documentation

- **logo** Generate icons and social preview - ([2824849](https://github.com/noirbizarre/git-tpl/commit/2824849ba8c5bf0a8d7c49ef6dfbb37afbdb88f7))
- Add the coverage, crates.io and release badges to the README - ([46b4304](https://github.com/noirbizarre/git-tpl/commit/46b430424771966a7c0109e310ed85e97c064cf7))
- Document the model, the commands and the decisions - ([a0792dd](https://github.com/noirbizarre/git-tpl/commit/a0792dd97d6504f60513eca307b49b3753da63d2))

### 🧪 Tests

- Cover the lifecycle against real Git repositories - ([e3709d7](https://github.com/noirbizarre/git-tpl/commit/e3709d7227758eb67d4989747e7f0952ca12d2cf))

### 🏗️ Build

- **mise** Update the lock file - ([298250b](https://github.com/noirbizarre/git-tpl/commit/298250b469f66d04926a368a07a2735a54a5b075))

### 🔧 CI

- Authenticate git-cliff's GitHub API calls - ([a134de6](https://github.com/noirbizarre/git-tpl/commit/a134de6680b06e4aeadd55917a394f064b32b69c))

### 🧹 Chores

- Set up the project tooling - ([6bfb252](https://github.com/noirbizarre/git-tpl/commit/6bfb25208b374cc83033dbd7eb1e5292e88f01be))

## ❤️ New Contributors

* @noirbizarre made their first contribution
