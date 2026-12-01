# Rotter

針對 Git diff 檢查程式註解的 Rust 專案。目前是 POC：`rotter extract` 擷取變更單元與相關註解，
輸出 JSON；語意判斷交給 coding agent 依 [共用 skill](skills/rotter-comment-review/SKILL.md) 執行。
skill 以 `rotter --skill` 隨 binary 發佈；`rotter integration install claude|grok|codex|copilot|droid|pi|letta|opencode` 註冊各宿主的回合結束 hook。

## 開發環境

Rust 工具鏈、rustfmt 與 Clippy 由 [mise.toml](mise.toml) 固定並管理。
Rust 套件依賴由 [Cargo.toml](Cargo.toml)／[Cargo.lock](Cargo.lock) 固定。
宿主需要已有 Git 與可用的 C 編譯器／平台 SDK，因為 Tree-sitter 會編譯原生 C 程式。

```sh
mise install
mise run check
```

`mise install` 安裝 `mise.toml` 固定的全部工具，包括 `lint` 用的 actionlint，以及 `sast`、`codeql`、
`crap`、`mutants` 任務用的分析工具。`check` 會執行 Rust 格式檢查、Clippy、actionlint 和全部測試。Node 與 Bun（`mise.toml` 固定為 26.13.1 與
1.4.4）用來在 [shim 測試](tests/shims.rs) 中以宿主實際使用的引擎執行 shim：pi 在兩者下各跑一次，
letta 用 Node，opencode 用 Bun；沒有安裝時該測試直接失敗，不會略過。任務不會自動安裝從全域 mise 設定
繼承的工具，因此首次使用須先執行上述安裝命令。

也可分別執行：

```sh
mise run fmt
mise run lint
mise run test-parsers
```

## 使用方式（POC）

```sh
cargo run --locked -- extract --worktree            # HEAD → 工作目錄（已暫存＋未暫存）
cargo run --locked -- extract --staged              # HEAD → index
cargo run --locked -- extract --base <rev>          # 指定版本 → 工作目錄
cargo run --locked -- extract --worktree --include-untracked -C <repo>
cargo run --locked -- extract --full -- src/ config/  # 全部追蹤檔案（工作目錄），不看 diff
```

`--` 後的 pathspec 適用所有模式，相對於目前目錄；不給就是整個 repo。

沒有副檔名也沒有 shebang 的檔案（例如被 source 的 shell helper）預設不在範圍內，可用
`--lang <glob>=<language>` 指定（可重複，第一個符合者生效，優先於副檔名與 shebang）：

```sh
rotter extract --full --lang '.mise/tasks/lib/*=bash' --lang '**/lib=bash' -- .mise/tasks
```

glob 以 repo 根目錄為基準，`*`、`?` 不跨目錄，`**` 可跨目錄。語言：go、lua、nix、bash、
sh（以 Bash grammar 解析）、yaml、toml、rust，以及設定檔中已啟用的外部語言（見下節）。
被覆寫的檔案 dialect 標為 `<lang>-by-override`。優先順序：`--lang` → 設定檔 `[overrides]` →
內建副檔名／shebang → 外部語言的 `filenames` → 外部語言的 `extensions`。

必須明確選一種模式，不會自動猜基準。退出碼：`0` 完整、`1` 已輸出 JSON 但有檔案未能完整分析
（語法錯誤、非 UTF-8 內容或路徑、含 NUL、zsh／ksh 腳本、衝突中的路徑等）、`2` 參數或 Git 錯誤。
有語法錯誤時狀態為 `partial`：仍輸出能解析的單元，與錯誤重疊者標 `overlaps_syntax_error`。

`--full` 以「每則註解」為起點，列出它所屬或說明的單元，每則註解只出現一次；沒有 before 側，
超過 80 行的單元原文會截斷（`text_truncated`）。輸出超過 5 MiB 時會在 stderr 提醒用 pathspec 縮小範圍。
`#!/bin/sh`、dash、ash 腳本以 Bash grammar 解析，dialect 標為 `*-parsed-as-bash`。
JSON schema 標為 `rotter.extract.poc/0`，仍可能變動。

每個變更檔案的 before／after 各自列出：

- `units`：變更所在的宣告、函式、binding 或設定鍵，含原文與範圍；
  另列出同檔案中使用變更名稱的單元（`selected_by: "reference"`，每個名稱最多 20 個）。
- `comments`：`leading`（緊接上方，Rust attribute 行可夾在中間；或在單元第一行、程式碼之前，
  如 `/* c */ fn f`）、`inside`、`trailing`
  （同一行尾）、`enclosing_leading`（外層單元上方）。相鄰的同類行註解合併成一個區塊；
  Go 指示、Lua 型別標註、ShellCheck 指示、shebang 等另標 `directive`，不與一般註解合併。
- `range.bytes` 是 UTF-8 byte offset（結尾不含），`range.lines` 是 1 起算的閉區間；
  `text` 必須等於快照在該範圍的原文（`text_truncated` 為 true 時只有該範圍的前 80 行）。`blob` 是該快照的 Git blob id，可用來核對。

CLI 只讀：Git 以 `GIT_OPTIONAL_LOCKS=0`、`core.fsmonitor=false` 執行，並透過私有 index 副本
（`GIT_INDEX_FILE`）讀取，避免 `git diff` refresh 時重寫 `.git/index`。`git` 只用 PATH 中
受信任、不在目前 repo 內的原生 `git`（相對項目、腳本、mise／asdf 等 shim 都會被略過；路徑上任一
目錄的擁有者不是你或 root、或可被群組／他人寫入時，該 PATH 項目也會被略過，例如 Homebrew 預設的
`/opt/homebrew/bin`，需 `chmod g-w` 後才會採用；排在所選 git 之前而被略過的項目列在
`integration status` 的 `git.detail`，找不到 git 時全部列在錯誤訊息中），每個 git
子程序的 TMPDIR 是私有的 scratch 目錄；hook 中的 git 另只拿到固定的環境變數。細節見
[宿主契約](docs/hosts.md)。只讀取內建與已啟用語言的檔案內容；其他檔案只列路徑。

Git 最低版本為 2.39.1（`safe.bareRepository` 自 2.38 起才有，CVE-2022-23521 的 `.gitattributes`
溢位在 2.39.1 修正；2.38.3 以上的 2.38 修補版也一律拒絕）。在第一次尋找 repo 之前（包括 CLI 與
hook 一開始的 `rev-parse --show-toplevel`）先在 repo 外執行 `git version`；版本較舊或無法辨識時
CLI 退出碼 2，hook 不阻擋：Claude hook 每個 session 以一則 `systemMessage` 提示，Grok hook 在 stderr 提示。

信任說明（repo 內容不受信任）：hook 會在宿主尚未信任的資料夾中執行，repo 的設定可能要求 git
執行指令。擷取期間的每個 git 呼叫（CLI 與 hook、所有模式）都停用以下由 repo 控制的指令路徑：

- filter driver：先以 `git config --null --name-only --get-regexp '^(filter|hook)\.'` 列出名稱
  （取 `filter.` 與最後一個 `.` 之間的文字，名稱含 `=`、`.` 或大小寫都保留），再對每個名稱以
  `--config-env=filter.<name>.<clean|smudge|process|required>=ROTTER_EMPTY_VALUE`（空值）清空；
  列舉失敗（退出碼不是 0／1）或輸出非 UTF-8 時拒絕擷取。
- hook：`core.hooksPath=/dev/null`；`diff.autoRefreshIndex=false`，git diff 不寫 index，
  `post-index-change` 等 index hook（檔案或 git ≥ 2.54 的設定式 hook）不會觸發；設定式 hook
  另以 `--config-env=hook.<name>.event=ROTTER_EMPTY_VALUE` 清空事件。沒有名稱的 `hook.event`
  鍵會讓擷取被拒絕。
- promisor lazy fetch（會執行 repo 的 `uploadpack`、`sshCommand`、`credential.helper`、
  `alternateRefsCommand` 等）：設定 `GIT_NO_LAZY_FETCH=1`，缺少的物件在該側顯示 `read_error`，
  HEAD 指向缺少的 commit 則是擷取錯誤（HEAD 無法解析才算「尚無 commit」）。git 2.39.1–2.45.0
  不依賴這個變數：repo 有 `extensions.partialClone`、`remote.*.promisor` 或
  `remote.*.partialclonefilter`（不論值，含沒有名稱的 `remote.promisor`）時，在讀取任何物件前
  拒絕（CLI 退出碼 2 並指出 partial clone／promisor；Claude hook 以 `systemMessage` 提示，Grok hook
  退出碼 0、stdout 為空、在 stderr 提示）。macOS
  內建的舊版 Apple Git（例如 2.39.x）因此無法處理 partial clone，請把較新的 git 放在 PATH 前面（其所在目錄須通過上述信任檢查）。
- 子模組：`git diff --ignore-submodules=dirty`，不在子模組中以其自身設定執行 `git status`
  （gitlink commit 的變更仍會列出並略過）。
- 隱含的 bare repo：`safe.bareRepository=explicit`，工作目錄內嵌的 bare repo 不會被採用。

因為 git 不再更新 stat 資訊，rotter 自行略過只有 stat 改變的檔案（worktree／base 模式，狀態 `M`、
after oid 全為 0、前後都是一般檔案且 mode 相同）：以不跟隨 symlink、不阻塞的描述子讀取工作目錄
檔案，把這些 bytes 餵給 `git hash-object --no-filters --stdin` 與 before blob 比對；改名與其他狀態
不略過。比對的是原始 bytes，所以 `core.autocrlf`、`ident`、`working-tree-encoding`、`text eol=…`
或 clean filter 會轉換內容的檔案，被碰過就可能顯示為已修改（雜訊）。

其他限制：repo 設定把 `diff.orderFile`、`core.excludesFile` 或 `include.path` 指向 FIFO 或巨大
檔案時，git 可能卡住或變慢（fail-open 的 DoS，以宿主的 hook timeout 為上限）。repo 的
`core.worktree` 決定 rotter 讀取哪個目錄，該目錄可能在 checkout 之外，列出的檔案會被解析進報告。

暫存檔：`TMPDIR`（未設時為平台預設：macOS 為使用者專屬的 `/var/folders/…/T`，Linux 為 `/tmp`）先經與設定檔相同的信任檢查（逐層解析 symlink，每一層目錄須屬於
使用者或 root，且不可被他人寫入，除非是 root 擁有的 sticky 目錄）。不安全的 TMPDIR、或解析後路徑
含 `:` 者，會在建立任何檔案前被拒絕（CLI 退出碼 2 並指出 TMPDIR；hook 以一則 `systemMessage`
提示）。共用 CI 上群組可寫的 TMPDIR 因此會失敗，請改用只有自己可寫的目錄。暫存目錄權限 0700；
每次 diff 使用自己的 `diff-<n>/` 子目錄，`before`／`after` 各以不跟隨 symlink 的方式新建一次，
Git 回傳後即刪除；`git diff --no-index` 以 `GIT_CEILING_DIRECTORIES=<暫存根目錄>` 執行。
私有 index 副本只從一般檔案複製（`.git/index` 是 FIFO、symlink 或裝置時直接報錯）。

## 輸出格式

每個指令（`extract`、`integration status`、`integration install|uninstall`、`parser list`、
`parser install`）預設在 stdout 輸出一份縮排 JSON（結尾換行），都帶 `"tool": "rotter"` 與
`"schema"`：`rotter.extract.poc/0`（內容與位元組不因本節改變）、`rotter.status/1`（15 個宿主依表格
順序：先 8 個支援的宿主，再 7 個不支援的；各有 `id`、`support`（stable／experimental／unsupported）、`state`（installed、not_installed、
mismatch、other_binary、foreign、error；不支援的宿主為 null。唯一例外：Claude 的 `settings.json`
無法讀取（例如是 FIFO）時，整個 `status` 以退出碼 2 失敗，而不是回報 `error`）、`path`、`detail`（沿用原本的文字）、
`notes`；另有 `compat`、`git`、`executable`）、`rotter.integration/1`（`host`、`action`、`result`：
installed、already_installed、updated、removed、not_installed，`path`、`notes`）、
`rotter.parsers/1`（`name`、`enabled`、`installed`、`path`、`source`、`detail`）與
`rotter.parser_install/1`（每個 grammar 的 `result`：installed、failed、skipped，以及 `notes`：
有安裝任何 grammar 時必定附上執行原生碼的提醒）。錯誤一律是 stderr 的 `rotter: <訊息>`、退出碼 2、
stdout 無內容；唯一例外是 `parser install` 途中失敗：仍在第一個失敗處停止，但 stdout 會輸出一份
文件（先前的 installed、失敗的 failed 附 `detail`、其餘 skipped），錯誤同時寫到 stderr，退出碼 2。
`hook`、`--skill`、`--help` 的輸出不變。

```sh
rotter extract --worktree --pretty                 # 人類閱讀用：每檔一節、單元含行號與程式碼
rotter integration status --pretty --color=never
```

`--pretty` 改印對齊、易讀的版本（extract：每個檔案一節，單元附行號範圍與原文、變更行標 `~`、
註解行上色、未完整分析的檔案標示狀態與 `detail`，最後一行為 `N files · M units · complete|incomplete`）；
退出碼不變。只有這個旗標會切換格式：環境變數、設定檔或是否為終端機都不影響（agent 常在 pty 下執行），
終端機只影響顏色。`--color=auto|always|never` 只接受 `=` 形式且必須搭配 `--pretty`（否則退出碼 2）；
預設 `auto` 在 stdout 是終端機、`NO_COLOR` 未設或為空、`TERM` 不是 `dumb` 時才上色，只用 ANSI SGR
且每行結束前重設。旗標放在子指令之後；`extract` 須放在 `--` 之前，`--` 之後一律是 pathspec
（`--help` 亦然）。`hook` 不接受這些旗標。

跳脫規則：JSON 只跳脫 U+0020 以下字元、`"` 與 `\`，因此不會輸出 7-bit 的 ESC／CSI／OSC，但 DEL
與 C1 控制字元（例如 U+009B、U+009D）及 bidi 字元原樣保留；repository 內容、宿主設定檔的片段、cc
或 git 的錯誤輸出都可能出現在字串中，JSON 的使用者須自行安全地呈現（預設 JSON 即使輸出到終端機也
不另外處理）。`--pretty` 的每個值都經過同一個清理函式：所有控制字元（C0、DEL、C1）、bidi 控制字元
（U+202A–U+202E、U+2066–U+2069、U+200E、U+200F、U+061C）與零寬字元（U+200B–U+200D、U+2060、
U+FEFF）顯示為 `\u{…}`；單行欄位的換行與 tab 也跳脫，程式碼保留 tab、CRLF 的 CR 不顯示、其他 CR
跳脫。stderr 的 `rotter: <訊息>` 也經過同樣處理。非 UTF-8 路徑在 `path` 中以替代字元顯示，
可能與其他路徑看起來相同；在範圍內的這種檔案不分析，狀態為 `non_utf8_path`，`detail` 以跳脫形式
列出原始 bytes（如 `a\x80.go`）。

## 設定檔與外部 parser（opt-in）

七種內建語言之外的 Tree-sitter grammar 須由使用者在設定檔啟用，並由使用者自己執行
`rotter parser install` 安裝。除了 `parser install`，rotter 不會下載或編譯任何東西；
`extract` 與 hook 只載入已安裝的 library，未安裝時該檔案狀態為 `parser_not_installed`。

設定檔位置：`$XDG_CONFIG_HOME/rotter/config.toml`（`XDG_CONFIG_HOME` 未設或為相對路徑時用
`$HOME/.config`；`HOME` 也未設時沒有設定檔，外部語言停用）。不會從 repo 或目前目錄讀取；
設定檔位於受檢 repo 內、路徑途中（包含任何 symlink 的目標）經過受檢 repo，或信任檢查失敗
（見上方規則；檔案本身須為一般檔案、屬於使用者或 root、不可被群組／他人寫入）時，會提示並停用
外部語言。home-manager 連到 `/nix/store` 的 root 擁有唯讀檔可通過。hook 的環境可能與執行
install 的 shell 不同。

殘留風險：「受檢 repo」只指 git 回報的最內層頂層。在巢狀 repo（例如 submodule）內執行時，位於
外層 repo 內的設定檔與快取（下方）不會因此停用；不要把 `XDG_CONFIG_HOME`、`XDG_CACHE_HOME`
指進任何 checkout。只比對最內層是刻意的：`~/.git` 這類 dotfiles repo 若也算，`~/.config` 與
`~/.cache` 會在 home 下每個 repo 中停用。

```toml
parse_timeout_seconds = 60        # 每個檔案的解析上限（內建與外部語言皆適用），1..=3600，預設 60
languages = ["python", "dockerfile"]  # 啟用 registry 中的 grammar

[language.lua2]                   # 自訂 grammar：path，或 url＋revision（＋location）
path = "/abs/or/relative-to-config-dir/src"   # 放 parser.c 的目錄
# url = "https://…"; revision = "<40 位 commit id>"; location = "sub/dir"（checkout 內含 src/ 的目錄）
symbol = "tree_sitter_lua"        # ^tree_sitter_[a-z0-9_]+$
extensions = ["lua2"]             # 不可與內建副檔名或其他外部語言重複
filenames = ["Luafile", "*.lua2rc"]   # 檔名或檔名 glob（不可含 /、**，不可只有萬用字元）
units = ["function_declaration"]  # 必填：視為單元的 node kind
functions = ["function_declaration"]
function_values = ["function_definition"]
attributes = []
comments = ["comment"]            # 預設 ["comment"]
directives = { "---@" = "lua_annotation" }   # 註解前綴 → directive 標籤；標籤 "shebang" 只在第 1 行成立，且與內建 shebang 一樣屬於整個檔案、不歸給下一個單元
references = true                 # 是否加入同檔案引用，預設 true

[overrides]
"scripts/*" = "bash"              # glob = 內建或已啟用語言
```

未知欄位與不合法值都是錯誤（CLI 退出碼 2；hook 以一則 `systemMessage` 提示並只用內建語言）。
名稱須符合 `^[a-z][a-z0-9_]*$` 且不是內建名稱；url 須以 `https://` 開頭；revision 須為完整 commit id。

Registry（`rotter parser list` 列出已啟用與可用項目；每項釘在最新 release tag 的 commit）：

| 名稱 | 版本 | 檔案 |
| --- | --- | --- |
| python | v0.25.0 | `.py`、`.pyi` |
| javascript | v0.25.0 | `.js`、`.mjs`、`.cjs`、`.jsx` |
| typescript | v0.23.2 | `.ts`、`.mts`、`.cts` |
| hcl | v1.2.0 | `.hcl`、`.tf`、`.tfvars` |
| dockerfile | v0.2.0 | `Dockerfile`、`Containerfile`、`Dockerfile.*`、`*.dockerfile` |

```sh
rotter parser list
rotter parser install              # 安裝全部已啟用的外部 grammar
rotter parser install python       # 或指定名稱
```

安裝：git grammar 以 `git fetch --depth 1` 取得釘選的 commit（樹中不可有 symlink 或 submodule），
本機 `path` grammar 只複製 `parser.c`、`scanner.c`（如有）與 `tree_sitter/*.h`（scanner 引用
其他標頭會編譯失敗；C++ scanner 不支援）。以 `cc` 在快取內的 staging 目錄逐檔編譯並連結，
library 放到 `$XDG_CACHE_HOME/rotter/parsers/<名稱>-<key>.{dylib,so}`（預設 `~/.cache`；
目錄權限 0700，檔名含 revision 或輸入內容的 hash，來源改變就需要重新安裝）。
子程序只拿到 allowlist 環境變數，因此：

- 不讀取 git 設定檔中的 `http.proxy`、`http.sslCAInfo` 等；請改用 `HTTPS_PROXY`、`SSL_CERT_FILE`、
  `GIT_SSL_CAINFO` 等環境變數。
- 需要 `LD_LIBRARY_PATH` 的工具鏈會失敗（fail closed）。
- PATH 上的 ccache／sccache wrapper 可能在 HOME 下寫入自己的快取。

信任說明：啟用 grammar 等於讓它的 C 程式碼在 rotter 程序內、於 hook 看到的每個 repo 中執行。
repo 內容（包含歷史中的舊版本）會交給它的 scanner 處理，所以 scanner 的記憶體安全錯誤就是以
使用者身分執行程式碼；library 的 constructor 在載入時就會執行。更新釘選的 revision 應視為
code review 事件。載入前檢查快取的每一層目錄與 library 的擁有者與權限，但不檢查 macOS
extended ACL（與 OpenSSH 相同）。快取位於受檢 repo 內、通往 `parsers/` 的路徑途中（包含任何
symlink 的目標）經過受檢 repo，或 `parsers/` 本身就是 repo 時，不會載入（巢狀 repo 的殘留風險
見上方設定檔一節）。

解析時限：每個檔案以 `parse_timeout_seconds` 為上限，逾時狀態為 `parse_timeout`，報告其餘部分照常。
時限只在 parser 步驟之間檢查：卡在 external scanner 自身 C 迴圈的情形不會被中斷，宿主的 hook
timeout 才是最終上限。hook 另有整體軟性期限（見下節）。

## 目前可驗證的範圍

`parse(Language, &str)` 選擇 Go、Lua、Nix、Bash、YAML、TOML 或 Rust grammar，
回傳語法樹或明確的解析錯誤。語法樹包含錯誤時，回傳 `ParseError::Syntax`。
原文範圍沿用 Tree-sitter 的 byte offset 與零起算 row／column，不自行改寫換行。

[parser 測試](tests/parsers.rs) 涵蓋：

- 七語言的變更前後固定檔案：程式值改變、註解保持原樣。
- 字串、Bash heredoc、Lua 長字串及 YAML block scalar 中的註解符號。
- Rust 文件註解與巢狀區塊註解，避免把內容子節點重複算成註解。
- UTF-8、CRLF 的原文、byte range 與位置，以及各語言的語法錯誤。
- Go 長函式中，遠離變更位置的前置註解仍存在於語法樹。

測試中的註解收集器只用來驗證 parser。這些測試不證明 Git diff 與註解的關聯已正確，
也不判斷自然語言註解是否符合程式。Bash 案例不代表完整 POSIX sh 或 zsh 支援。

[擷取測試](tests/extract.rs) 以暫存 Git repo 驗證三種 diff 模式、尚無 HEAD、新增／刪除／
改名、未追蹤檔、衝突路徑、NUL 內容、Unicode／CRLF／特殊檔名、七語言的註解關聯、
函式值、同檔案引用上限、
不完整狀態與退出碼，並確認執行前後 index、狀態與檔案內容不變。
[repo 指令測試](tests/repo_commands.rs) 以會建立標記檔的 filter、hook、promisor 與子模組 fixture，
經 hook 與 CLI 確認標記從未出現，並各以一般 git 在重建的 fixture 上作為正向對照。

## 安裝

推送 `v<版本>` tag 時，[release workflow](.github/workflows/release.yml) 建置 macOS arm64
與 Linux glibc（x86_64、arm64）的封存檔，發佈為 GitHub release，並附上
[packslip](https://packslip.dev) 簽章清單 `packslip.sigstore.json`（tag 須與 `Cargo.toml` 的版本相同）。
安裝時會驗證簽章與 digest，不執行下載的程式碼：

```sh
packslip install github.com/charliie-dev/rotter
mise use packslip:github.com/charliie-dev/rotter   # 或交給 mise 管理
```

封存檔根目錄是 `rotter` binary 與 `skills/rotter-comment-review/`；清單把後者宣告為 `skill` 資源。
沒有 musl 版（rotter 要 dlopen `parser install` 編譯的 grammar，靜態 musl binary 做不到），也沒有
Windows 版（使用 Unix 專屬 API）。從原始碼安裝：

```sh
cargo install --path . --locked
```

## MCP server

`rotter mcp` 在 stdin／stdout 上提供 [Model Context Protocol](https://modelcontextprotocol.io/specification/2026-07-28)
server，只支援協定 2026-07-28：沒有 `initialize` 握手，每個請求都要在 `_meta` 帶
`io.modelcontextprotocol/protocolVersion` 與 `io.modelcontextprotocol/clientCapabilities`，
版本不符時回 `-32022`（`data.supported` 列出可用版本）。只認得舊版 `initialize` 的 client
會收到 `-32601`，錯誤訊息寫明支援的版本。stdout 只輸出 MCP 訊息；stdin 關閉後，回應完已讀入的請求即結束。

MCP server 由 client 啟動，不受 host 的讀取限制與沙箱約束，所以 tool 只讀取頂層目錄位於
`--root` 之內的 repo（可重複指定；未指定時為工作目錄所屬的 repo，連同它位在頂層之外的 git 目錄，
例如 submodule 或 `--separate-git-dir`；git 在那裡找不到 repo 時則為工作目錄
本身）。`directory` 先解析成實際路徑、確認在 root 內，才在那裡執行 git；repo 的 git 目錄與共用 git
目錄（`commondir` 可把一般的 `.git` 指向別的 repo）也須在 root 內，唯一的例外是主 repo 為這個
worktree 登記的 linked worktree（登記項目位在主 repo 的 `worktrees/` 下，其 `gitdir` 檔指回這個
worktree，而 worktree 的 `.git` 是一般檔案）。`--root` 指向 repo 的子目錄時，該 repo 不在範圍內。擷取時會
確認讀到的仍是檢查過的那個 repo。這是防止模型讀到範圍外 repo 的界線，不是沙箱：能在 root 內同時
改動檔案系統的程式，仍可能在檢查與讀取之間把路徑換掉；linked worktree 的共用 git 目錄也不在檢查範圍。
檢查只看 top level、git 目錄與共用 git 目錄的位置，不看 git 目錄的內容：其中的 `objects`、`refs`
若是指向 root 外的 symlink，或 `objects/info/alternates` 指向 root 外的物件庫，git 仍會讀到外部 repo
的資料。index 也在 git 目錄裡：被改寫成列出 `../x` 這類路徑時，rotter 自己不讀它，但 worktree 與 base
模式的 `git diff` 仍會查詢甚至讀取該路徑，報告因此可能顯示 root 外的檔案是否存在、與 tree 內檔案多相似。

| 功能 | 內容 |
| --- | --- |
| `server/discover` | 支援的版本、`tools` 與 `prompts` 能力、使用說明 |
| tool `extract` | 唯讀；參數 `mode`（staged／worktree／base／full）、`base`、`directory`（預設為 server 的工作目錄）、`include_untracked`、`paths`、`lang`。與 `rotter extract` 走同一段程式；報告放在 `structuredContent`，同一份 JSON 也放在第一段文字內容，CLI 會印到 stderr 的提示接在後面。參數值或擷取錯誤以 `isError: true` 回傳 |
| prompt `rotter-comment-review` | 與此 binary 相符的審查 skill（同 `rotter --skill`），前面加一段 CLI 與 tool 參數、結束碼與結果的對照 |

清單與 discover 結果附 `ttlMs`、`cacheScope: "public"`。執行中或排隊中的請求被取消
（`notifications/cancelled`）時不再回應：排隊中的不會執行，執行中的 extract 跳過還沒開始的檔案，
只等目前這個檔案處理完；指向已回應或不存在請求的取消會被忽略。
client 設定範例（client 須支援協定 2026-07-28）：

```json
{ "mcpServers": { "rotter": { "command": "rotter", "args": ["mcp", "--root", "/path/to/repo"] } } }
```

## Agent 整合

skill 已編進 binary，不需另外安裝或維護：`rotter --skill` 印出與此版本相符的審查 skill。

```sh
rotter integration install claude     # 在 Claude Code settings.json 加入 Stop hook
rotter integration install grok       # 寫入 Grok Build 的 hooks/rotter.json
rotter integration install copilot    # 寫入 GitHub Copilot CLI 的 hooks/rotter.json
rotter integration install codex      # 實驗性：在 Codex 的 hooks.json 加入 Stop hook
rotter integration install droid      # 實驗性：在 Factory Droid 的 hooks.json 加入 Stop hook
rotter integration install pi         # 實驗性：寫入 Pi 的 extensions/rotter-review.ts
rotter integration install letta      # 實驗性：寫入 Letta Code 的 mods/rotter-review.js
rotter integration install opencode   # 實驗性：寫入 OpenCode 的 plugins/rotter-review.js
rotter integration status             # 各宿主的狀態、相容性檢查與 binary 信任檢查
rotter integration uninstall claude
rotter integration uninstall grok
```

範圍內共 15 個宿主（狀態、目錄環境變數 → fallback、安裝指令）；實驗性的宿主在 `status` 的
`support` 為 `experimental`（rotter 作者未在真實宿主上執行過，見上方指令清單）：

| 宿主 | 狀態 | 目錄：環境變數 → fallback | 安裝指令 |
| --- | --- | --- | --- |
| claude | 已出貨 | `CLAUDE_CONFIG_DIR` → `~/.claude` | `rotter integration install claude` |
| grok | 已出貨 | `GROK_HOME` → `~/.grok` | `rotter integration install grok` |
| codex | 實驗性 | `CODEX_HOME` → `~/.codex` | `rotter integration install codex` |
| copilot | 已出貨 | `COPILOT_HOME` → `~/.copilot` | `rotter integration install copilot` |
| droid | 實驗性 | 無變數 → `~/.factory` | `rotter integration install droid` |
| pi | 實驗性 | `PI_CODING_AGENT_DIR` → `~/.pi/agent` | `rotter integration install pi` |
| letta | 實驗性 | 無變數 → `~/.letta` | `rotter integration install letta` |
| opencode | 實驗性 | `OPENCODE_CONFIG_DIR` → `$XDG_CONFIG_HOME/opencode` → `~/.config/opencode` | `rotter integration install opencode` |
| omp | 不支援：尚未支援（TODO） | — | 拒絕，退出碼 2 |
| kilo | 不支援：尚未支援（TODO） | — | 拒絕，退出碼 2 |
| hermes | 不支援：尚未支援（TODO） | — | 拒絕，退出碼 2 |
| mastracode | 不支援（見下） | `~/.mastracode`（無變數） | 拒絕，退出碼 2 |
| devin | 不支援（見下） | `XDG_CONFIG_HOME` → `~/.config/devin` | 拒絕，退出碼 2 |
| cursor | 不支援（見下） | `CURSOR_CONFIG_DIR`（不含 hooks）→ `~/.cursor` | 拒絕，退出碼 2 |
| antigravity-cli | 不支援（見下） | `~/.gemini/config`（無變數） | 拒絕，退出碼 2 |

中國廠商的 agent（kimi、qwen、qodercli）刻意不在範圍內，不會出現在上表、`status` 或
`install`／`uninstall` 的宿主清單中。

兩個宿主的 hook 指令都是 `'<rotter 絕對路徑>' hook claude-stop || true`／`… hook grok-stop || true`：
binary 被移除或換成不認得該子指令的舊版時，也不會以退出碼 2 迫使宿主續跑。每個
`rotter hook <任何名稱>` 都以退出碼 0 結束（未知名稱只在 stderr 提示）。`timeout` 為
`max(60, parse_timeout_seconds + 30)`；**修改 `parse_timeout_seconds` 後須重新執行 install**，
`status` 的 `detail` 會顯示 `installed (timeout N, expected M)`（`state` 為 `mismatch`）。install 前先檢查 binary 本身：它與上層每一層
目錄須屬於使用者或 root 且不可被群組／他人寫入，路徑不可含 `$`、`` ` ``、NUL 或換行（Grok 會
展開指令中的 `$VAR`）；不符時退出碼 2、不寫入任何檔案，`status` 的 `executable` 也會顯示（`trusted: false`）。
宿主目錄位於 git work tree 內時 install 一律拒絕（checkout 或 commit 可能改變 hook）；`status` 的
`git` 顯示 hook 會用的 git，或為何沒有可用的 git。擁有權的確切形式與各宿主的來源見
[宿主契約](docs/hosts.md)。

Claude Code：`install` 在 `$CLAUDE_CONFIG_DIR/settings.json`（預設 `~/.claude/settings.json`）的
`hooks.Stop` 加入上述指令。修改前把原內容備份成 `settings.json.rotter-bak`（權限 0600），
重複執行不會重複加入，binary 路徑、timeout 或舊的指令形式（沒有 `|| true`）改變時會更新成一筆；
其他設定與 hooks 不動。`uninstall` 只移除這一筆（兩種形式皆可），並刪除 `settings.json.rotter-bak`
（即使沒有安裝過；只刪一般檔案，symlink 等會保留並提示）。settings.json 以暫存檔（0600，不跟隨
symlink）原子替換並保留原權限；settings.json 本身須是一般檔案（symlink、FIFO 會報錯）、屬於
使用者且群組／他人不可寫（否則提示 `chmod go-w`），含重複 key 時拒絕改寫；`CLAUDE_CONFIG_DIR`
目錄須已存在（不會建立）。只有確切的 `'<路徑>' hook claude-stop || true` 形式算是 rotter 的項目，
其他項目不動；uninstall 只移除 rotter 自己清空的 group；寫入前重讀檔案，期間被改過就放棄。

Grok Build：Grok 的 home 為絕對路徑的 `$GROK_HOME`，否則為 `$HOME/.grok`（相對的 `GROK_HOME`
被忽略；兩者皆無時退出碼 2）。home 必須已存在，經與設定檔相同的逐層信任解析後，home 與其中的
`hooks/` 都須是屬於使用者本人（不接受 root）、群組／他人不可寫的目錄；`hooks/` 不存在時以 0700
建立（不建立上層目錄）。`install` 寫入 `hooks/rotter.json`，這個檔案完全屬於 rotter（仿 herdr 的
`herdr.json`，不做備份），內容恰為
`{"hooks":{"Stop":[{"hooks":[{"type":"command","command":"…","timeout":N}]}]}}`：先以
create_new＋O_NOFOLLOW 建立權限恰為 0600 的 `rotter.json.rotter-tmp`（不以 `.json` 結尾，Grok 不會
載入；殘留的一般檔案會先刪除），再 rename。既有的 `rotter.json` 若是 symlink 或非一般檔案、不屬於
使用者、群組／他人可寫，或不是上述格式（多了 `env`、`matcher`、其他事件等），install 與 uninstall
都以退出碼 2 結束並保留原檔；寫入或刪除前重讀，內容與檢查時不同（或原本不存在的檔案出現了）也一樣，
重讀之後仍有很小的空窗（見[宿主契約](docs/hosts.md)）。`uninstall` 只刪除通過上述檢查的檔案；不存在時顯示 `not installed`。

Codex（實驗性）：`$CODEX_HOME/hooks.json`（預設 `~/.codex`），合併方式與 Claude 相同（備份為
`hooks.json.rotter-bak`），但在原位置更新 rotter 的項目，不讓其他 hook 移位；Codex 只執行在 `/hooks`
信任過的 hook，install 或更新後須到 `/hooks` 信任一次，`status` 也會提醒並顯示 `[features] hooks`。
Copilot CLI：`$COPILOT_HOME/hooks/rotter.json`（預設 `~/.copilot`），rotter 自有的檔案，規則同 Grok，
內容為 `{"version":1,"hooks":{"agentStop":[{"type":"command","bash":"…","timeoutSec":N}]}}`。
Factory Droid（實驗性）：`~/.factory/hooks.json`（沒有目錄變數），合併方式同 Codex；`hooks.json`
不存在而 `settings.json`／`settings.local.json` 仍宣告 `hooks` 時拒絕建立（Droid 只在沒有
`hooks.json` 時才讀那些 hook）。mastracode、devin、cursor、antigravity-cli 目前不支援，
`status` 列出原因。各宿主的欄位、出處與不支援的理由見[宿主契約](docs/hosts.md)。

Pi、Letta Code 與 OpenCode（實驗性，shim 宿主）：這三個宿主沒有指令型 hook，只載入程式碼，所以
rotter 寫入一個自己擁有的小程式（shim）：Pi 為 `$PI_CODING_AGENT_DIR/extensions/rotter-review.ts`
（預設 `~/.pi/agent`，相對路徑的變數被忽略），Letta 為 `~/.letta/mods/rotter-review.js`（Letta 的
載入器不讀目錄變數），OpenCode 為 `$OPENCODE_CONFIG_DIR/plugins/rotter-review.js`（沒有絕對路徑的
變數時為 `$XDG_CONFIG_HOME/opencode`，再其次 `~/.config/opencode`；OpenCode 兩個目錄都會載入）。
宿主目錄須已存在，`extensions/`／`mods/`／`plugins/` 不存在時以 0700 建立，shim 權限恰為
0600。shim 由內嵌的範本產生，只有兩個變數：binary 路徑（以 JSON 字串字面值放在一處，不可含控制
字元、U+2028、U+2029、`$`、`` ` ``）與 timeout（`max(60, parse_timeout_seconds + 30)`；Pi 與 Letta
會等待 handler，上限 120 秒，OpenCode 不等待，不設上限）。只有與 rotter 出過的某個範本版本的產生結果逐位元組相同的檔案才算
rotter 的；其他內容是「foreign code at rotter's path」，install／uninstall 都以退出碼 2 結束並保留原檔；
寫入或刪除前重讀，內容與檢查時不同（或原本不存在的檔案出現了）也一樣，重讀之後仍有很小的空窗。

shim 在 Pi 的 `agent_before_settle`（只在執行 `completed` 時）、Letta 的 `turn_end`（只在
`stopReason` 為 `end_turn` 時）或 OpenCode 的 `session.idle`（只處理沒有 `parentID` 的頂層
session，而且最後一則訊息是正常結束回合的 assistant 訊息：沒有 error、已完成，並符合 OpenCode
結束迴圈的條件，見 [docs/hosts.md](docs/hosts.md)）以 `child_process.spawn` 直接執行 `rotter hook <host> --timeout <n>`
（不經 shell、不用 `exec`／`spawnSync`），stdin 只有 `session_id` 與 `cwd`，環境只有 PATH 與
LANG（不傳 `process.env`），stdout 超過 64 KiB、非 JSON、`continue` 不是字串、逾時（殺掉整個
process group）或任何錯誤都靜默結束，同一個 session 同時只跑一次；rotter 結束後 stdout 仍被留下來的子孫程序
握著時，shim 殺掉 rotter 的 process group 並關閉 stdout，所以回覆不會等到逾時（自己開 session 而離開
group 的子孫程序不會被殺）；每個 session 連續要求的上限由 rotter 本身負責。rotter 回
`{"continue":"…"}`，shim 把它加成 Pi 的 `custom_message`（並要求一次續跑）、Letta 的續跑訊息，或
以 OpenCode 的 `client.session.promptAsync` 送出一則**看得見的新使用者訊息**（內容只有固定文字、
數量、cwd 與引用過的 binary 路徑，沒有報告內容或檔名；送出前已放開該 session「同時只跑一次」的標記，所以
注入的那一輪結束時照常交給 rotter 計數）。rotter 端這三個宿主的 HOME 取自密碼資料庫，XDG_*、ROTTER_*、TMPDIR 一律忽略（見
[宿主契約](docs/hosts.md) 的 env-injectable 一節），`--timeout` 只會縮短執行時間。

信任：shim 在宿主每次啟動時自動載入並在宿主程序內執行，宿主不會詢問；能改寫它的人本來就能改寫
使用者的宿主設定與其他 extension／mod／plugin，因此不另外防護。OpenCode 的 project plugin
（`.opencode/plugins/`）本來就在同一個程序內執行任意程式碼。Pi 的 release binary（Bun 編譯）會讀取工作目錄
的 `.env`，可以改變 Pi 程序與 shim 看到的 PATH；PATH 仍受 git 選擇規則約束，其他變數不會傳給 rotter。

相容性：Grok 預設（`[compat.claude] hooks = true`）也會執行 `~/.claude/settings.json`（固定路徑）
中的 hooks。`status` 以唯讀方式檢查 `$HOME/.claude/settings.json`：含 rotter 項目時 `compat` 為
`found`，`detail` 為 `found a Claude entry that Grok's Claude compatibility can pick up (whether compat is enabled was not checked)`；
無法讀取或不尋常的檔案（權限 0000、FIFO 等）只顯示 `unknown`，不會讓 `status` 失敗。
它不判斷 `GROK_CLAUDE_HOOKS_ENABLED` 或 `[compat.claude]` 的實際設定。已安裝 Claude 整合且 Grok
的相容性開啟時，Grok 整合是選用的；若不想兩者重疊，請停用其中一個（uninstall 其一，或關閉 Grok
的 Claude 相容性）。兩者同時啟用時，同一份報告只會被要求一次（見下方去重）。

`rotter hook claude-stop`／`grok-stop` 每次宿主要結束回合時，在 session 的工作目錄執行
`rotter extract --worktree --include-untracked`；若有關聯到註解的變更單元，就回傳
`decision: "block"`，請 agent 依 `rotter --skill` 審查：回報註解與程式的矛盾，並刪除 agent 這次自己新增或修改、但不必要的註解（無法確定是自己改的就只回報）。由 hook 造成的續跑（`stop_hook_active`／
`stopHookActive`）一律放行，所以每回合最多多一次審查；`reason` 存在且不是 `end_turn` 時（Grok
session 結束時的 `channel_closed`／`shutdown`，其決定會被忽略）直接放行、不執行 git。Grok hook 的
session 來自 `sessionId`，工作目錄來自 `cwd`，沒有時用 `workspaceRoot`，且須是絕對路徑、不含控制
字元，否則不做任何事；`reason`、`lastAssistantMessage` 不會被輸出。Claude hook 以
`systemMessage` 顯示非阻擋的訊息；Grok 沒有 `systemMessage`，Grok hook 的 stdout 只會是決定 JSON
或空白，提示寫到 stderr（Grok 只在失敗時顯示），因此不標記為已提示，每次都會再寫。
`hook claude`／`hook grok` 與 `hook claude-stop`／`hook grok-stop` 是同一個 hook。每個宿主在每個
session 最多連續要求兩次審查，下一次改為靜默並把計數歸零（沒有要求的 Stop 也會歸零）；計數無法
讀寫，或缺少可用的 session id 時，一律不要求（fail closed）。

去重：狀態存放在 `${XDG_STATE_HOME:-~/.local/state}/rotter/`（可用絕對路徑的 `ROTTER_STATE_DIR`
改；沒有可用的絕對路徑時不去重，迴圈上限也無法計數，因此不會要求審查）。每個宿主在每個 session 有一個「上次阻擋」欄位
（`claude-stop/`、`grok-stop/`），內容是 repo 頂層路徑（`git rev-parse --show-toplevel`，不是原始
cwd）加報告內容的 fingerprint。報告與任一宿主的欄位相同時不再要求；阻擋的 JSON 寫出並 flush 到
stdout 之後，才更新發出阻擋的那個宿主的欄位。因此原生 Grok hook 與 Claude 相容項目對同一份報告
只要求一次；兩者因 timeout 不同而得到不同報告時各要求一次，之後都不再要求；報告改變後又變回先前
內容時，可能再要求一次（除非另一宿主上次阻擋的正是它）。非阻擋的提示（設定提示、「無法分析」、
擷取失敗）另存於 `claude-stop-notes/`、`claude-stop-errors/`，只比對最近一次，與上述欄位無關。
兩個 hook 若同時執行，偶爾可能重複要求（可接受）。

hook 的整體軟性期限為 `min(依目前設定計算的 timeout, 已安裝項目的 timeout) − 15 秒`：Claude 只讀
使用者層級的 settings.json（project／local／managed 設定不會讀到，估計值可能偏長）；Grok 讀
`hooks/rotter.json`（不跟隨 symlink、FIFO 不會卡住），讀不到時以 Grok 的預設 600 秒計。
期限過後尚未開始的檔案直接標 `parse_timeout`。這只涵蓋逐檔的讀取、diff、解析與關聯：
git 子程序或單一慢檔案仍可能超時，宿主 timeout 才是硬上限。`|| true` 讓 sh 成為 rotter 的父程序；
宿主逾時只殺 sh 時，rotter 會跑到軟性期限為止。

Grok 整合尚未在真實的 Grok session 實測（包括 Grok 是否依序執行 Stop handler、逾時時如何結束
子程序）。其他限制與進度見 [階段計畫](PLAN.md)；套件來源見
[parser 依賴查核](docs/parser-dependencies.md)。原始研究保留在
[2026-09-17 交接](HANDOFF-2026-09-17.md)。
