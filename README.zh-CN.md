# goz-win7

[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Platform: Windows 7 SP1 x64](https://img.shields.io/badge/platform-Windows%207%20SP1%20x64-0078D6.svg)](#系统要求)
[![Rust](https://img.shields.io/badge/rust-1.94%2B-orange.svg)](rust-toolchain.toml)

[English](README.md) | **简体中文**

**goz-win7** 是 **goz**（*göz*，读作 /ɟøz/）的 Windows 7 SP1 x64 分支。goz 是用 Rust 编写的 Windows NTFS 即时文件搜索引擎。本分支为非官方分支，与上游作者没有关联，也未获其背书；原始 MIT 版权、许可证与署名均保留（见 [NOTICE](NOTICE) 和 [LICENSE](LICENSE)）。

goz-win7 会索引固定 NTFS 卷上的所有文件名，并在个位数毫秒内回答子串查询；你可以从命令行（`goz-win7.exe`）使用，也可以通过 `\\.\pipe\goz-win7-v1` 命名管道从自己的程序中调用。daemon 为 `goz-win7d.exe`，Windows 服务名为 `goz-win7`。

## 特性

- **快。** 在同一台机器、相同结果集的[基准测试](docs/BENCHMARKS.md)中，每个查询都比 Everything 快 1.8 到 6.1 倍。名称按排序顺序保存，因此对三百万个匹配项按名称排序时，第一页约 50 ms 即可到达，无需实际排序。
- **轻。** 约 397 万条目的索引，在大量查询下常驻内存约 215 MB，空闲时约 12 MB。
- **实时。** 跟踪 NTFS USN 日志，因此文件变化时索引保持同步，包括 Everything 1.4 会漏掉的硬链接重命名。日志大小按卷自动设置（2 TB 磁盘约保留四天变化，而不是 Windows 默认的 32 MB），因磁盘故障卡住或退出的跟踪线程会被取消或自动恢复，后接入的固定磁盘会在半分钟内开始索引。已索引的外接磁盘可在 goz-win7d 运行时安全移除：Windows 请求时 goz-win7d 会释放它，若未实际移除则重新索引。
- **可脚本化。** 原生 `--json` 输出，并兼容一部分 `es.exe` 参数与退出码，可直接接入现有 Everything 工作流。
- **如实报告状态。** 每个卷都会报告它是已确认同步、仍在索引、正在重扫还是离线；daemon 启动后立即回答查询，并在所有卷索引完成前标记为不完整。它绝不会悄悄返回过期结果。

## 系统要求

- **Windows 7 SP1，64 位**，并安装 KB2670838（见 GUI 分支的 [docs/WIN7.md](https://github.com/realxumai/goz-win7/blob/win7/docs/WIN7.md)）。它读取 NTFS MFT 和 USN 日志；仅支持 NTFS 卷。
- 若从源码构建，需要 `rust-toolchain.toml` 中固定的工具链。

## 安装

GUI 分支的便携版 Release zip 同时包含 `goz-win7.exe`、`goz-win7d.exe` 和 `goz-win7-gui.exe`；见该仓库的 Releases 页面。若从源码构建：

```
cargo build --release --target x86_64-win7-windows-msvc -Z build-std=std,panic_abort
```

无论哪种方式，都会得到两个引擎二进制（Win7 构建位于 `target\x86_64-win7-windows-msvc\release`）：

| 二进制     | 作用                                                                              |
| ---------- | --------------------------------------------------------------------------------- |
| `goz-win7d.exe` | 索引 daemon。以提升权限运行；持有索引并回答查询。                                  |
| `goz-win7.exe`  | 命令行客户端。以普通权限运行；与 daemon 通信。                                      |

在提升权限的终端中运行 daemon：

```
.\target\release\goz-win7d.exe run --console
```

或将其安装为自动启动的 Windows 服务（需提升权限）：

```
.\target\release\goz-win7d.exe install     # 注册并启动
.\target\release\goz-win7d.exe status      # 查看状态
.\target\release\goz-win7d.exe uninstall   # 停止并删除
```

daemon 未运行时，`goz-win7` 会说明 `goz-win7` 服务处于哪种状态（未安装、已停止、已禁用或仍在启动），并逐行打印修复命令。

## 用法

在任意终端中查询运行中的 daemon：

```
# 全局搜索
goz-win7 report.pdf

# 限定文件夹、限制结果数、增加列、排序、导出
goz-win7 -path C:\Users\me invoice -n 50 -size -dm -sort-path -export-csv out.csv

# 按修改日期筛选：自然日按本地午夜划分
goz-win7 invoice dm:lastmonth
goz-win7 dm:">=2024-01-01" ext:pdf

# OR、NOT 和分组（需按 shell 规则加引号，见下文）
goz-win7 -argv "report|invoice !draft"
goz-win7 -argv "<ext:pdf size:>1mb>|ext:docx dm:thisyear"

# 文件内容，由 goz-win7 自身读取；可与其他词组合
goz-win7 *.cs content:TODO
goz-win7 -sort-extension -path C:\src

# 机器可读输出
goz-win7 --json kernel32.dll

# 索引与 daemon 状态
goz-win7 --status

# 属性、创建/访问日期及其列和排序
goz-win7 /ah -attrib -dc -sort-date-created ext:log
goz-win7 attrib:rs dc:thisyear

# goz-win7d 的索引选项（Everything 的“选项 > 索引”）
goz-win7 --config get
goz-win7 --config set index_date_created=1 index_attributes=1   # 需要提权
```

`goz-win7` 像 `es.exe` 一样解析命令行，并接受 `es.exe` 的搜索、排序和输出开关，前缀可用 `-` 或 `/`：`-path`、`-parent`、`-parent-path`、`-n`、`-o`、`-i`、`-p`、`-r`、`-ww`、`-a`、`-prefix`、`-suffix`、`-ignore-punctuation`、`-ignore-white-space`、`/ad`、`/a-d`，属性过滤 `/a<attributes>`（`/ah`、`/a-h`、`/ar-hs`：`R H S D A V X N T L C O I E U P M` 中每个字母表示条目具有该属性，前面加 `-` 表示缺少该属性），`/s`、`/on`、`/o-s`、`/oe`，`-sort` 系列（含 `-sort-extension`、`-sort-date-created`、`-sort-date-accessed`、`-sort-attributes`、`-sort-date-recently-changed`），`-size`、`-dm`、`-dc`、`-da`、`-attributes`、`-rc`、`-csv`、`-tsv`、`-efu`、`-txt`、`-m3u`、`-m3u8`、`-json`，以及各自的 `-export-*` 形式等；`goz-win7 --help` 会列出全部开关。它使用与 `es.exe` 一致的退出码。`es.exe` 有而 goz-win7 没有的开关（如 `-date-run`、`-highlight`）会像未知开关一样以 `6` 退出，而不是把开关文本当作搜索词。大小排序会按文件夹总大小排列文件夹（见[文件夹大小](#文件夹大小)）。排序时，没有该值的条目总排在最后，无论升序还是降序：尚未读取大小或日期的文件、关闭文件夹大小时按大小排序的文件夹，以及 goz-win7d 尚未见过其最近修改日期的条目（Everything 在升序排序中会把它们排在前面）。Everything 在所有排序中都会把文件夹排在文件前；goz-win7 则将它们混排。`goz-win7` 的 es 风格输出与以前一样，文件夹的大小单元格为空。扩展名排序（`-sort-extension`、`-sort ext`、`/oe`、`/o-e`）与 Everything 一致：先按名称排文件夹，再排无扩展名文件，最后按扩展名、同一扩展名内按名称排文件（`.hidden` 的扩展名是 `hidden`，`a.tar.gz` 的扩展名是 `gz`）；降序则完全相反，文件夹最后。Everything 只有在开启 `fast_extension_sort` 时才为其保留预计算顺序，而该选项默认关闭；goz-win7 不需要，因为它会按从每个名称读取的键对所找到的匹配项排序。

`es.exe` 的搜索开关会转换为下文的搜索语法：`-ww`（`-w`、`-whole-word`）、`-a`（`-diacritics`）、`-prefix`、`-suffix`、`-ignore-punctuation` 和 `-ignore-white-space` 分别变成搜索文本前的 `?ww:`、`?diacritics:`、`?prefix:`、`?suffix:`、`?nopunc:` 和 `?nows:`，它们的 `-no-` 形式会再次关闭。`-r PATTERN`（`-regex`）是 `es.exe` 的正则模式：整个搜索文本（包括 `PATTERN`）是一个正则表达式（`goz-win7 -r "^report_\d+\.pdf$"`）。`-parent DIR` 只保留直接位于 `DIR` 中的条目（`parent:`），`-parent-path PATH` 搜索 `PATH` 所在文件夹之下；两者都会像 `-path` 一样转为绝对路径。

引号在命令行中保持原意：`goz-win7 "annual report"` 查找该短语，`goz-win7 annual report` 查找同时含这两个词的名称。若程序像 Node 的 `execFile` 那样自行加引号、每次把整个搜索作为一个参数传入，应把 `-argv` 放在最前（`es.exe` 也接受）：此时该参数按其中的词解释，而不是一个短语。

`--json` 输出一个对象：`total`（全部匹配数）、`items`、`more`（`-n` 截断时为 true）、`volumes_incomplete`、`metadata_pending` 和 `generation`（始终为 0，仅为兼容保留）。

使用 `-size` 和 `-dm` 时，列表显示 `es.exe` 的控制台列：大小右对齐（按区域设置分组数字），然后是本地时间 `YYYY-MM-DDTHH:MM:SS`，最后是路径。`-dc`、`-da` 和 `-rc` 以同样方式增加创建时间、访问时间和最近修改时间，`-attributes` 增加属性字母（与 Everything 列显示一致，如 `RHSA`、`HD`）；CSV 或文件列表则把属性写成数字。

### 索引选项

goz-win7d 提供 Everything 1.5 的“选项 > 索引”开关，沿用 Everything 的名称与默认值：

| 选项 | 默认 | 在 goz-win7 中的作用 |
| --- | --- | --- |
| `index_folder_size` | 开 | 每个文件夹的大小是其下所有文件的总和（见[文件夹大小](#文件夹大小)）；关闭时文件夹大小未知 |
| `index_date_created` | 关 | 在索引中保留每个条目的创建时间 |
| `index_date_accessed` | 关 | 在索引中保留每个条目的访问时间 |
| `index_attributes` | 关 | 在索引中保留每个条目的属性 |
| `index_recent_changes` | 关 | 保留最近修改时间：goz-win7d 在日志中看到创建、写入、移动或重命名该条目的时间 |
| `fast_size_sort`、`fast_date_modified_sort` | 开 | 接受、保存并报告（见下文） |
| `fast_date_created_sort`、`fast_date_accessed_sort`、`fast_attributes_sort`、`fast_extension_sort` | 关 | 接受、保存并报告（见下文） |

`goz-win7 --config get` 打印这些选项；`goz-win7 --config set index_attributes=1 ...` 修改它们，goz-win7d 只允许令牌为提升管理员身份的调用者修改（请从提升权限的提示符运行；其他人会得到“needs administrator”，退出码 `4`）。goz-win7d 将它们保存在 `%SystemRoot%\Logs\goz-win7\goz-win7d.ini`，与日志放在一起；所有人可读，只有管理员和 SYSTEM 可改。

关闭的列不占任何内存。开启的日期列每条目占 8 字节（保存精确 FILETIME，因此按创建时间排序时同一秒内创建的文件顺序与 Everything 一致），属性列每条目占 2 字节（Everything 字母所命名位的固定映射）：在 400 万条目的卷上，一个日期列约 32 MB，属性列约 8 MB。开启后，列在后台构建：在日志批次之间每次处理一个卷 MFT 缓冲区，`goz-win7 --status` 显示进度；完成后计入已索引（`Hello.features` 中的 `indexed:date_created` 等）。关闭后立即释放。引导阶段在读取名称和大小的同一遍 MFT 中填充已开启的列，日志和实时补充器保持其更新。最近修改时间与 Everything 一样，对每个条目初始未知，goz-win7d 每看到一次变化就设置它。

与 Everything 一样，未索引的属性仍然可用，只是更慢：页面显示的行会在索引锁之外从磁盘读取列值；需要该属性的搜索或排序分两步执行：先用弱化到 NOT 下允许程度的条件找到候选，goz-win7d 在释放索引锁后按 FRN 从磁盘读取它们的值，再进行第二次精确搜索。该读取计入查询的 10 秒预算，因此单独对整个卷执行 `attrib:h` 会因太慢被拒绝，而 `attrib:h ext:dll` 很快。最近修改时间只存在于索引中，所以关闭 `index_recent_changes` 时每个条目都未知：`rc:today` 找不到任何内容，`!rc:today` 找到全部，与 Everything 一致。

`fast_*_sort` 开关要求 Everything 为某列保留排序顺序。goz-win7 在查询需要时于索引锁下用整数键排序：在 300 万条目的合成卷上实测，按创建时间全排序耗时 127 ms，按修改时间 92 ms，按属性 248 ms（大多数行在少数属性集上相同，因此用名称决胜，名称秩已并入键中）。对 300 万条目中的 240 万个匹配项做扩展名排序耗时 217 ms，前 100 行 37 ms。这些都不足以慢到需要保留顺序——保留顺序每列每条目要多 4 字节，且每次变化都要维护——因此 goz-win7 不保留任何顺序：这些开关会被接受、保存并报告，但不改变行为。

`goz-win7 -h`（或 `-?`）打印简要帮助，`goz-win7 --help` 打印完整参考：每个开关、搜索语法和退出码。`goz-win7 --version` 打印客户端版本，`goz-win7 --server-version` 打印运行中 daemon 的版本。除 `--server-version` 外都不需要 daemon。

### 搜索语法

goz-win7 读取 Everything 1.5 的搜索语法。`goz-win7 --help` 会简要列出，规则如下：

| 语法 | 含义 | 示例 |
| --- | --- | --- |
| 空格 | AND | `report pdf` |
| `\|` 或 `or:` | OR。与 Everything 一样，它比 AND 结合得更紧：`a b\|c` 表示 `a` AND（`b` OR `c`）。`?and-precedence:` 会为其后的运算符反转这一规则 | `report\|invoice` |
| `!` 或 `not:` | NOT，仅在词首有效（`wow!.txt` 是名称） | `report !draft`、`!ext:tmp` |
| `< >` | 分组；`<>` 表示全部 | `<ext:pdf size:>1mb>\|ext:docx` |
| `and:` | 作为词的 AND | `a and: b` |
| `"..."` | 短语：其中的空格、`\|`、`!`、`<`、`>` 都是文本；通配符仍是通配符 | `"annual report"` |
| `*`、`?` | 通配符。不带 `\` 时匹配整个名称；带 `\` 时从任意文件夹边界匹配完整路径的结尾，且 `*` 和 `?` 不跨文件夹；`**` 跨文件夹。末尾 `\` 表示“其下” | `*.iso`、`src\*.rs`（直接位于 `src` 文件夹）、`src\**\*.rs`（其下任意层级）、`windows\*\` |
| `\`、`d:` | 仅文件夹；D: 盘上的全部内容 | `\ build`、`d: *.iso` |
| `&vert:`、`&excl:`、`&lt:`、`&gt:`、`&quot:`、`&sp:`、`&#33:` ... | 一个字面字符 | `a&vert:b` |

大小写和重音与 Everything 一样被忽略：`cafe` 找到 `Café`，`strasse` 找到 `Straße`，`kirmizi` 找到 `kırmızı`，全角字母、连字（`ﬁ`）和上标（`²`）会匹配其普通形式。折叠时保留名称中的谚文和浊音假名，以及以符号书写元音的文字（天城文、泰文、希伯来文、阿拉伯文）的元音符号。

修饰符可置于词或 `<group>` 前（`case:<Foo Bar>`），可叠加（`file:case:ww:Report`），接受 Everything 带或不带连字符的别名，用 `no` 关闭（`nocase:`、`no-path:`），以 `?` 开头（`?case:`）时作用于其后所有词：
`case:`（单独使用或 `case:0`/`case:1` 时是整个搜索的开关，与 goz-win7 以往一致；`case:` 也匹配重音，因为名称按存储形式比较）、`diacritics:`/`diac:`（匹配重音：`diacritics:café` 找到 `café` 而非 `cafe`）、`regex:`（见下文）、`path:`、`file:`/`files:`、`folder:`/`folders:`、`dir:`、`ww:`/`wholeword:`、`prefix:`、`suffix:`、`whole:`/`exact:`、`startwith:`/`^:`、`endwith:`/`$:`、`nopunc:`（`ignore-punctuation:`）、`nows:`（`ignore-whitespace:`）、`starall:`（`*` 跨文件夹）、`nowildcards:`、`metric:`（1000 进制大小）、`no-!:`（词的 `!` 作为文本），以及 `matchpath:`（所有词匹配完整路径，同 `-p`）。

函数接受一个值、以 `;` 分隔的值列表（OR），或 `<...|...>` 值组：

- `ext:pdf;docx`：扩展名，仅文件；单独的 `ext:` 表示无扩展名文件，`ext:mp?` 接受通配符，`ext:tar.gz` 是后缀。`extension:` 表示“包含”。
- `size:`：`size:>1mb`、`size:<=4kb`、`size:1kb..2mb`、`size:1.5mb`；`size:1kb` 是 1024 到 2047 字节（最后一位数字所写的一个单位），`size:=1024` 为精确值；常量 `empty`、`tiny`、`small`、`medium`、`large`、`huge`、`gigantic`、`unknown`。文件夹大小开启（默认）时，`size:` 按总大小匹配文件夹，与 Everything 一致：`folder: size:>1gb` 列出总大小超过 1 GB 的文件夹，`size:empty` 列出空文件夹。
- `dm:`（`date:`、`datemodified:`）：见下文。`dc:`（`datecreated:`、`date-created:`）、`da:`（`dateaccessed:`、`date-accessed:`）和 `rc:`（`recentchange:`、`date-recently-changed:`）对创建时间、访问时间和最近修改时间接受相同的值（来源见索引选项）；`rc:!today` 保留最近修改时间未知的条目，`!rc:today` 也一样，与 Everything 一致。
- `attrib:`（`attributes:`、`attr:`）：按 Everything 的字母（任意大小写）匹配具有所有命名属性的条目：`A` 存档、`C` 压缩、`D` 目录、`E` 加密、`H` 隐藏、`I` 未内容索引、`L` 重解析点、`M` 数据访问时召回、`N` 普通、`O` 脱机、`P` 固定、`R` 只读、`S` 系统、`T` 临时、`U` 未固定、`V` 完整性流、`X` 无清理数据；也可用数字、十进制或 `0x` 十六进制（`attrib:0x200` 为稀疏）。与运行中的 Everything 1.5 一样，其他字符会被忽略（`attrib:!h` 等同 `attrib:h`，`attrib:` 和 `attrib:q` 匹配全部，错误十六进制为 0）；`!attrib:h` 表示非隐藏的文件和文件夹。
- `len:>40`（名称长度；配合 `path:` 时为完整路径长度）、`namelen:`、`pathlen:`、`pathpartlen:`、`extlen:`。
- `parent:C:\src`（`infolder:`）：直接位于该文件夹中的条目；`ancestor:C:\src`：其下所有内容。两者都接受绝对路径。
- `name:`、`stem:`、`full-path:`、`location:`（`pp:`）、`parent-name:`：路径相应部分中的文本。
- `parent-count:2`（`depth:`、`parents:`）：条目上方有多少层文件夹（盘符也计入），因此 `C:\Windows` 为 1，`C:\Windows\System32` 为 2。`child-count:`、`child-file-count:`、`child-folder-count:`：文件夹包含多少条目、文件或文件夹；只匹配文件夹，因此 `child-count:!2` 是条目数不为 2 的文件夹（`!child-count:2` 还包括其他一切）。`empty:` 是不含任何内容的文件夹；`empty:temp` 是名称含 `temp` 的空文件夹。计数基于 goz-win7 已索引的内容，与 Everything 一致。
- `child:*.mp3`：包含名称匹配条目的文件夹（`child-file:`、`child-folder:` 仅限文件或文件夹）；`descendant:thumbs.db` 任意深度（`descendant-file:`、`descendant-folder:`）；`sibling:desktop.ini` 是其文件夹中还包含同名条目的条目（不计算自身；`sibling-file:`、`sibling-folder:`）；`ancestor-name:"Program Files"` 位于同名文件夹之下的条目。值是对另一个名称的词，可带修饰符（`whole:ancestor-name:windows`、`case:child:README`、`regex:child:^cmd`）、`;` 列表或 `<a|b>` 组；前导 `!` 是文本，与 Everything 一致（`folder: !child:*.jpg` 是没有 JPG 的文件夹）。根的名称是其挂载前缀（`C:`），与 Everything 用路径命名根一致，因此 `ancestor-name:c` 对 C: 上的所有内容成立。别名 `child-name:`、`sibling-name:`（及其 `-file-`、`-folder-` 形式）等同于 `child:` 和 `sibling:`。
- `parent-child:x`：其文件夹包含名为 `x` 的条目的条目，包括该条目自身；`parent-sibling:x` 是其文件夹的文件夹包含该条目的条目，因此文件夹自身名称也算（运行中的 Everything 1.5 如此回答，尽管其帮助说父级不计）；`ancestor-child:.gitignore` 是包含 `.gitignore` 的文件夹之下的所有内容，盘根也作为文件夹计入；`ancestor-sibling:x` 是“其文件夹的文件夹包含 x”的文件夹之下所有内容。它们同样有 `-file:` 和 `-folder:` 形式，并像 `child:` 一样读取值：`!whole:ancestor-child-file:.gitignore` 会排除含 `.gitignore` 文件夹下的所有文件夹、子文件夹和文件。
- `descendant-count:>1000`：任意深度下包含超过 1,000 个条目的文件夹（`descendant-file-count:`、`descendant-folder-count:`）；`sibling-count:0` 是其文件夹中唯一的条目（自身永不计数；`sibling-file-count:`、`sibling-folder-count:`）。空值表示任意非 0 计数。只有文件夹有后代，因此 `descendant-count:!1` 保留单独文件夹，而每个条目都有同级可计数。
- `child-file-size:>1gb`：包含该大小文件的文件夹；`child-date-modified:today`（`childdm:`）包含当时修改过的条目的文件夹（`child-file-date-modified:`/`childfiledm:`、`child-folder-date-modified:`/`childfolderdm:`）；`total-child-size:>10mb` 是其文件大小之和（不含子文件夹）超过阈值的文件夹。值自身的 `!` 保留不包含此类条目的文件夹（`child-file-size:!0` 包括空文件夹）。`child-size:` 和 `child-folder-size:` 会被拒绝：Everything 在此比较子文件夹大小，goz-win7 尚未实现。
- 上述相关条目的函数（`total-child-size:` 除外）在搜索前按卷计算一次：子搜索的词作用于名称，大小或日期测试作用于条目，计数遍历文件夹，匹配结果通过文件夹链接映射为文件夹集合，每条目一两位；一个查询最多可含 8 个此类函数。
- `audio:`、`zip:`、`doc:`、`exe:`、`image:`（`pic:`）、`video:`：Everything 1.5 自带的筛选器，含扩展名列表；`audio:beatles` 是音频 AND beatles。
- `content:invoice`：内容包含该文本的文件。goz-win7d 从不打开文件；goz-win7 CLI 在你的账户下自行读取（见下文“内容搜索”）。`utf8content:`、`utf16content:`（`unicode-content:`、`utf16le-content:`、`wchar-content:`、`contentw:`、`wcontent:`）、`utf16becontent:` 和 `ansicontent:`（`contenta:`）按指定编码读取每个文件。

`regex:` 使词成为正则表达式（Rust `regex` crate 语法：无反向引用和环视，线性时间匹配）。其文本延伸到下一个空格，`|` 和 `;` 包含在内（`regex:^foo|^bar` 是一个表达式；含空格的用引号，`regex:"^annual report"`）；`regex*:` 取搜索剩余部分。它按存储形式匹配名称（含重音），除非有 `case:` 否则不区分大小写；有 `path:`、`matchpath:` 或含转义分隔符（`regex:windows\\system32`）时匹配完整路径。`regex:stem:^a` 测试某一部分。模式每个匹配都包含的字面文本（`^kernel32_\d+\.dll$` 中的 `kernel32_`，按模式的大小写规则）会先被查找，因此模式的开销约等于该文本的普通词。一个查询最多含 8 个正则；crate 拒绝的模式，或编译超过 512 KiB 的模式（`\w{10}` 即十个 Unicode 单词字符，约是大字符类重复的上限；`(?-u:\w)` 和 `[a-z0-9_]` 很小）会以退出码 `4` 和原因退出。

比较符放在值前：`=`、`==`、`!=`、`<`、`<=`、`>`、`>=`；`size:!1kb` 表示除该大小外的任意大小。范围是 `a..b`（或 `a-b`），含端点，顺序可颠倒。

`dm:`（或 `date:`、`datemodified:`）接受 `today`、`yesterday`、`tomorrow`、`now`、`thisweek`/`thismonth`/`thisyear`、`lastweek`/`lastmonth`/`lastyear`（滚动：最近 7 天/月/年，与 Everything 1.5 一致）、`prevweek`/`prevmonth`/`prevyear`（上一个日历周期；goz-win7 0.6 称之为 `last*`）、`nextweek`、`prev2months`、`next3days`、`coming2weeks`、年龄（`7days`、`last2hours`、`3mo`）、`mtd`/`ytd`、月份和星期名（`may`、`dec2025`、`mon` 为星期一）、年/月/日/时（`2024`、`24`、`2024-05`、`2024-05-01`、`20240501`、`2024-05-01T10`、按区域日期顺序的 `5/1/2024`）、`unknown`，每个都可放在比较符后，或作为范围 `2024-01-01..2024-03-31`。年龄按年龄比较：`dm:<30days` 比 30 天新，`dm:>30days` 更旧。自然日按本机时区的午夜划分，一周从服务区域格式的周首日开始；goz-win7 尚未读取日期的文件只匹配 `dm:unknown`。

尚不支持、会以退出码 `4` 和指明名称的消息拒绝的功能：扩展 `wildcards:`、组展开（`gr<a|e>y`）、`root:`（列出卷本身）、goz-win7 尚未回答的相关条目函数（`child-size:`、`child-folder-size:` 和 `parent-size:`，它们比较文件夹大小）或需要 goz-win7 未索引内容的函数（子条目的创建/访问/最近修改/运行时间、运行次数和属性形式，`ancestor-attrib:`、`parent-date-created:`；出现次数；从磁盘读取的计数），Everything 的 `$name:` 替换（`*.txt !sibling:$stem:.doc` 会为每个条目填入自己的 stem，因此词因条目而异，不是对搜索的重写），其他日期函数（`date-changed:`、`date-run:` ...），其他内容函数（`binary-content:`、`text-plain-content:`、`content-max-size:` ...），季度、ISO 周和日期通配符。与 Everything 不同，goz-win7 会拒绝格式错误的搜索文本，而不是猜测：不平衡的 `<` 或 `>` 会以退出码 `4` 和列位置退出。

在命令行中，cmd 和 PowerShell 会把 `|`、`<`、`>` 当作自己的元字符。可以转义它们（cmd 中 `goz-win7 report^|invoice`，PowerShell 中 `goz-win7 'report|invoice'`），或先传 `-argv` 再给整个搜索文本加引号，两者都可行：`goz-win7 -argv "report|invoice !draft"`。不带 `-argv` 时，引号按 `es.exe` 的规则进入搜索：`goz-win7 "a|b"` 搜索短语 `a|b`，含 `<` 或 `>` 的值要单独加引号，如 `goz-win7 size:">1mb"`。`-ad`、`-a-d` 和 `-p` 作用于整个搜索，包括运算符。

#### 内容搜索

`content:TEXT` 匹配内容包含 `TEXT` 的文件，读取方式与 Everything 1.5 一致（已对照运行中的 Everything 1.5.0.1424b，wave 9）：

- Everything 的纯文本扩展名（`txt`、`log`、`cs`、`json`、`md` ... 即其 `text_plain_extensions`）中的文件，按字节顺序标记读取（UTF-8、UTF-16LE、UTF-16BE）；无标记时，若零字节表明为 UTF-16LE 则按 UTF-16LE，若为有效 UTF-8 则按 UTF-8，否则按 ANSI 代码页。无标记的 UTF-16BE 文件不会按 UTF-16BE 读取，与 Everything 一致。
- 其他文件按 ANSI 代码页字节、UTF-8，以及从任一字节开始的 UTF-16LE 和 UTF-16BE 搜索。Windows 通过 null 筛选器读取的文件（`.bin`、`.exe`、`.dll`、`.zip`：`HKEY_CLASSES_ROOT\.ext\PersistentHandler`）没有文本，与 Everything 一致。Everything 会运行真正的 IFilter（PDF、Office）读取文档文本；goz-win7 不会，而是把此类文件按字节搜索，因此能发现明文存储的文本，但发现不了格式压缩后的文本。
- `utf8content:`、`utf16content:`、`utf16becontent:` 和 `ansicontent:` 按各自编码读取每个文件，开头的字节顺序标记会被丢弃。
- 文本匹配方式与名称相同：除非有 `case:` 或 `diacritics:` 否则忽略大小写和重音（`content:cafe` 找到 `café`，`content:strasse` 找到 `Straße`），支持 `ww:`、`prefix:`、`suffix:`、`startwith:`、`endwith:`、`whole:`、`nopunc:`、`nows:` 和 `regex:`（除非 `case:` 否则不区分大小写），以及作用于整个搜索的 `?mod:` 或 es 的 `-ww`、`-case`。`*`、`?` 和 `;` 在内容值中是文本，与 Everything 一致。值组可包含多个：`content:<invoice paid>`（全部）、`content:<invoice|receipt>`（任一）。文件夹没有内容。
- 一个搜索最多含 3 个内容词，可位于布尔结构的任意位置（`*.log !content:error|content:<warn retry>`）；第 4 个会以退出码 `4` 拒绝。对于 n 个词，CLI 向 goz-win7d 发起 2^n 个查询，每个查询把内容词替换为恒真或恒假的常量，并记录每个条目匹配了哪些；全部匹配则匹配，全部不匹配则不匹配，其余才读取，逐个词进行，且在其答案仍可能改变结果时读取。这对任意 AND、OR、NOT 和分组结构都是精确的。
- 每个候选都会被读取，因此像 `content:x` 这样单独的搜索会读取所有卷上的每个文件，与 Everything 一致：请与名称、扩展名、路径、大小或日期组合。CLI 在读取前持有候选，因此若其他条件留下超过 1,000,000 个条目（单独 `content:x`、`!content:x`），会像 goz-win7-gui 一样以退出码 `4` 和原因拒绝，而不是全部放入内存。文件按 8 MiB 窗口、最多 8 个线程读取；每个窗口重复前一窗口最后 256 KiB，因此文本词跨窗口边界也能找到，无论其位置（跨边界的 `regex:` 匹配、或那里的 `^` 和 `$`，可能与 Everything 不同）。无法读取的文件，或数据不在磁盘上的文件（未下载的云文件，读取会触发下载；或脱机文件），没有内容。
- 控制台显示 stderr 时，会显示已读取的文件数；Ctrl+C 停止搜索且不写出结果，goz-win7 按程序被 Ctrl+C 结束的方式退出（`0xC000013A`）。排序、`-o`、`-n`、`-get-result-count` 和 `-get-total-size` 作用于整个搜索，与 Everything 一致。

goz-win7d 对每个卷的每次查询最多搜索 10 秒，因此一个搜索不会长期阻塞索引更新和其他搜索。需要更长时间的搜索（例如许多没有字母可查的通配符词）会被拒绝，goz-win7 以退出码 4 退出。客户端离开后，搜索也会停止。

要查看搜索时间花在哪里，设置 `GOZ_TIMING=1`：goz-win7 会在 stderr 末尾输出 Windows 启动耗时、到达 goz-win7d、获取第一页和最后一页以及完成的时间。goz-win7d 可把每个查询自身一侧的耗时（锁等待、匹配、构建行、写管道）记录到 `%SystemRoot%\Logs\goz-win7\goz-win7d.log`；该行只包含查询长度、范围和排序，从不包含文本。请从提升权限的提示符开启，删除该值即可关闭：

```
reg add HKLM\SYSTEM\CurrentControlSet\Services\goz-win7 /v Environment /t REG_MULTI_SZ /d "RUST_LOG=info,goz-win7d::query=debug" /f
net stop goz-win7 && net start goz-win7
```

### 文件夹大小

与 Everything 1.5 一样（`index_folder_size` 默认开启），goz-win7d 会索引文件夹大小：文件夹大小是其下任意深度所有文件的总和。硬链接文件的每个名称都在所在位置计数，因此包含一个 300 字节文件两个链接的文件夹为 600 字节；联接点是空文件夹（NTFS 如此存储），因此加 0，其目标不会重复计算；稀疏文件（如内容不在磁盘上的云占位符）计算其大小，而非磁盘占用；文件计算主数据流，不计算备用流。这些结果与运行中的 Everything 1.5 对相同文件给出的总计一致。索引卷时求和一次（500 万条目约十分之一秒），之后在文件创建、调整大小、删除、移动以及文件夹连同内容移动时保持最新，开销与文件夹深度成正比。每次压缩都会重新求和，因此遗漏的更新会自行修复。它们不占额外内存：每个文件夹本来就有大小槽位。

文件夹大小在无法精确时保持未知：其卷仍在索引时，以及索引未能读取全部大小的卷上（直到重新索引）。`Hello.features` 在所有卷总计完成前列出 `folder_sizes`。文件夹大小会进入协议的 `size` 字段、`size:` 和大小排序；`-get-total-size` 仍只对匹配文件求和，与 `es.exe` 一致。

### 供程序使用：goz-win7d 支持什么，以及变化通知

与 goz-win7d 分开构建的客户端应先发送 `Hello`：其回复的 `features` 列出此 goz-win7d 在 v0.6.0 所讲协议 1 之外还理解的能力，客户端据此只请求支持的部分。旧版 goz-win7d 不发送 `features`，视为没有额外能力。

- `watch`：在独立连接上发送 `{"t":"Watch","volumes":["C:\\"],"min_interval_ms":250}`（或 `"volumes":null` 表示所有卷，包括稍后发现的卷）。goz-win7d 回复 `{"t":"Watching"}`，然后在应用被监视卷的变化后发送 `{"t":"Changed","volumes":[{"mount":"C:\\","generation":42}]}`：一次日志批次、为变化文件读取的大小和日期、硬链接协调、文件夹大小求和/清除/校正、重建、卷出现或消失。`max(min_interval_ms, 100)` ms 内的变化合并到一帧，因此客户端最多以该频率重跑搜索，而非轮询。关闭管道结束监视，在其连接上发送请求也会结束。一个进程最多持有 16 个监视，goz-win7d 最多 64 个；监视不计入查询共享的 64 个连接。管道安全性和客户端对所有者检查与其他请求相同。
- `sort:extension`：`Extension` 排序键；`sort:date_created`、`sort:date_accessed`、`sort:attributes` 和 `sort:date_recently_changed` 为同名键。未索引该列的排序键会在查询预算内读取每个匹配项的值。
- `columns`：查询标志 `want_ctime`、`want_atime`、`want_attrib` 和 `want_rtime`，向每行添加创建时间、访问时间、最近修改时间和属性（二进制页的 `iflags` 位 3、6、4、5，值按位顺序位于现有字段之后）；未索引的列会为页面中的行从磁盘读取，无法读取时为 `null`。
- `config`：`GetConfig` 和 `SetConfig`（见[索引选项](#索引选项)）。goz-win7d 根据连接携带的令牌判断 `SetConfig`，而非客户端进程，因此客户端应在以识别级模拟（`SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION`，允许 goz-win7d 读取客户端身份但不以其身份操作）打开的连接上发送；匿名连接会得到“needs administrator”。
- `folder_sizes`、`indexed:date_created`、`indexed:date_accessed`、`indexed:attributes`、`indexed:recent_changes`：在该属性已索引且每个卷上都稳定后列出。

## 性能

goz-win7 对比 Everything 1.4.1.1032（`es.exe` 1.1.0.30），同一台机器，各自预热。单个子串词，双方均 `-sort name`，完整结果集，2 次预热后 6 次运行的中位数，交错执行。单位毫秒；**加粗**为更快。

| 查询                     | 匹配数    | Everything（文件） | goz-win7（文件） | Everything（管道） | goz-win7（管道） |
| ------------------------ | --------: | ----------------: | ---------: | ----------------: | ---------: |
| `kernel32.dll`           | 38        | 47.5              | **27.0**   | 32.0              | **14.0**   |
| `.pdf`                   | 424       | 51.0              | **27.0**   | 39.5              | **14.5**   |
| `.config`                | 4,287     | 71.5              | **35.0**   | 44.0              | **18.5**   |
| `.mui`                   | 21,789    | 148.0             | **39.0**   | 93.5              | **26.5**   |
| `.dll`                   | 141,666   | 724.0             | **139.0**  | 416.5             | **119.0**  |
| `e`（约占全部文件 73%）  | 2,884,148 | 14,700            | **2,394**  | 7,511             | **2,470**  |

每个单元格都更快：文件模式快 1.8 到 6.1 倍，管道模式快 2.3 到 3.5 倍。

内存，同一台机器，索引约 397 万条目且各自预热：

| 指标                                            | Everything | goz-win7        |
| ----------------------------------------------- | ---------: | ---------: |
| 随附二进制大小                                  | **2.3 MB** | 4.1 MB     |
| 提交内存（私有字节）                            | 527 MB     | **525 MB** |
| 常驻内存，索引完成后空闲                        | 369 MB     | **12 MB**  |
| 常驻内存，大量查询后稳定                        | 554 MB     | **215 MB** |
| 常驻内存，峰值（完整排序导出）                  | 1.2 GB     | **0.56 GB** |
| 提交内存，峰值（同一查询）                      | 1.2 GB     | **0.71 GB** |

此后索引本身也缩小了（用 `memsim` 示例从真实列表重放 510 万条目）：卷上线时使用 443 MB，分配 450 MB，而此前为 468/492；私有字节为 481 MB 而非 522。文件夹作用域索引占用 5 MB 而非 43 MB；按卷 MFT 记录数确定大小的构建不再让列占用两倍于其内容的空间（峰值分配从 830 MB 降至 483 MB）；实时索引必须增长的缓冲区、名称顺序合并和压缩都在搜索继续运行时构建：日志批次阻塞搜索的最长时间从 29 ms 降至 1.6 ms。

除“更大的（静态链接）二进制”一行外，goz-win7 赢得所有内存行。两个峰值行按 v0.3.0 重新测量，该版本把查询匹配保存为 16 字节引用并按页构建路径：同一导出的提交内存峰值曾为 1.5 GB。硬件与方法见 [docs/BENCHMARKS.md](docs/BENCHMARKS.md)。

## 工作原理

goz-win7 是一个由四个 crate 组成的小型 workspace：纯逻辑、与操作系统无关的 core（解析、索引、查询引擎），一层轻薄的 `unsafe` Win32 封装，一个索引 daemon，以及一个 CLI 客户端。设计说明（包括索引如何保持一致、硬链接协调如何工作）见 [docs/DESIGN.md](docs/DESIGN.md)。

## 安全

daemon 以提升权限运行，并从原始 MFT 读取索引文件名，这会绕过逐文件的 NTFS ACL。任何已认证的本地用户都可以查询生成的索引（文件名、大小和时间戳，不含文件内容），这与 Everything 的信任模型相同。完整模型和漏洞报告方式见 [docs/SECURITY.md](docs/SECURITY.md)。

## 贡献

欢迎提交 Issue 和 Pull Request。

## 许可证

原始作品 Copyright (c) 2026 Mustafa Ahci，按 [MIT License](LICENSE) 授权；该版权与许可证原文保持不变。修改部分 Copyright (c) 2026 goz-win7 contributors，同样以 MIT 条款发布。分支署名见 [NOTICE](NOTICE)。二进制的第三方许可见 GUI 分支的 `THIRD_PARTY_LICENSES.txt` 和便携版 Release zip。