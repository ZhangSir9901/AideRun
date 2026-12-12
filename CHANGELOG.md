<!-- AideRun - 便携版一体化启动器更新日志（简体中文） -->
# 更新日志 (AideRun)

## [1.3.15] - 2026-12-12

### 启动自检全链路极速优化与官方 IDE 版本检测倒挂根治
- **前置代理自检升级为「L1 极速快车道 + L2 并发竞速」，显著缩短开屏等待 (`src/proxy.rs`)**：
  - **L1 极速快车道**：启动优先直接并发探测已配置的自定义代理、`config.json`、Windows 系统代理与环境变量（TCP `250ms` + 短超时 `curl` `2s/3s` 单地址校验）；只要常用代理通畅即刻放行秒开面板，彻底跳过 20+ 本地端口扫表与系统进程枚举；
  - **L2 并发竞速回退**：仅当 L1 未命中时，才将活跃本地端口与「直连 / TUN 透明代理模式」放入并发竞速池同时验证，任意通道率先连通立即返回，杜绝串行干等超时的漫长黑屏等待。
- **主面板状态「轻重彻底解耦 + 内存缓存 + 后台异步预热」 (`src/gui.rs`, `src/toolbox.rs`, `assets/panel.html`)**：
  - **首屏毫秒级出窗渲染**：`build_dashboard_state()` 剥离全盘 `data/` 目录递归统计与本地多组件 `.exe` 版本探查，仅读取 Tab 1 必需的轻量信息并秒级推送；后续常规交互（多开窗口、新建项目、分身启动）直接复用缓存，零卡顿响应；
  - **重型盘点与智能清理后台静默预热**：`run_smart_daily_clean_if_due()`、`measure_path_size(&paths.data_dir)` 与 `scan_clean_breakdown()` 统一移入首次 `init_state` 后的独立后台线程与 `DiskCleanCache` 内存缓存，新增 `refresh_clean` 独立动作按需重算；
  - **便携组件并发探测**：`collect_component_statuses()` 使用 `std::thread::scope` 并发探查 `innounp` / `uv` / `7zip` / `MinGit` / `Node.js` 本地状态与版本号，并同步写入 `components_cache`；前端 Tab 2/4 同步补充后台扫描占位提示，清理/升级/安装后自动失效刷新。
- **根治官方 IDE 版本检测倒挂（本地新版误报官方旧版）并新增手动重新检测 (`src/net.rs`, `src/upgrade.rs`, `src/gui.rs`, `assets/panel.html`)**：
  - **实现精准三态 HTTP HEAD 探测**：新增 `HeadProbeStatus`（`Available` / `NotFound` / `NetworkError`）与 `probe_http_head_status`，连接超时放宽至 8s、总超时 12s，严格读取 curl 返回的真实 HTTP 状态码，不再将代理首连抖动或网络超时一律混淆为“版本不存在”；
  - **杜绝降级误报**：遇到 `NetworkError` 自动退避重试 1 次；**唯有明确收到 HTTP 404/410 (`NotFound`) 时**才允许跳过当前版本检查上一历史版；若最高语义版本重试后仍遇瞬时波动则保留官方最新最高版本；
  - **Tab 3 升级面板新增「🔄 重新检测」按钮**：`check_update` IPC 支持 `force: true` 跳过缓存强制刷新官方发布页，版本号同步更新至 `v1.3.15`。

## [1.3.14] - 2026-12-09

### 彻底移除第三方 `version.dll` 代理插件，升级为原生零注入三通道免 TUN 代理引擎
- **全面移除 `antigravity-proxy` (`version.dll`) 部署逻辑 (`assets/preboot.html`, `src/bootstrap.rs`, `src/preboot_gui.rs`)**：
  - 鉴于新版 Antigravity IDE (`2.10.0+` / `agy.exe`) 已原生内置读取 Windows 系统代理及标准代理环境变量能力，AideRun 从首次便携部署引导页中正式下线「部署免 TUN 强制代理工具 (`antigravity-proxy`)」选项与 `deploy_antigravity_proxy` 外部压缩包下载逻辑；
  - 彻底告别第三方 DLL 注入带来的杀软误报风险、外部仓库下载耗时与跨版本 Hook 兼容性隐患（对老用户目录中可能历史遗留的 `version.dll` / `config.json` 仍保留保护与只读兼容）。
- **升级为「原生零注入三通道免 TUN 代理引擎」 (`src/proxy.rs`, `src/env.rs`, `src/launch.rs`)**：
  - **通道 ①（伴生 HTTP 端口智能优先）**：新增 `prefer_http_companion_endpoint`，当探测到本地仅存在 SOCKS5 端口（如 v2rayN `10808`、Clash `7891`）时，自动探测同客户端开放的 HTTP 伴生端口（如 `10809`、`7890`），优先走原生标准 HTTP 代理，彻底杜绝 Node.js Undici 对 `socks5://` 协议报错；
  - **通道 ②（全进程环境变量精准注入 + 回环直连防护）**：注入完整大小写 `HTTP_PROXY` / `HTTPS_PROXY` / `ALL_PROXY`，并新增注入 `NO_PROXY=localhost,127.0.0.1,::1`（含小写），保障 IDE 主进程与本地 `agy.exe --hub-port` 通信零劫持延迟；
  - **通道 ③（Electron 原生 CLI 参数直传）**：拉起 `Antigravity IDE.exe` 时自动传递官方原生 `--proxy-server=...` 与 `--proxy-bypass-list=<-loopback>` 参数，即使未开启系统代理开关也可实现单进程免 TUN 直连。
- **体检诊断、控制台文案与说明文档全面同步 (`src/doctor.rs`, `assets/panel.html`, `README.md`, `assets/badges/version.svg`)**：
  - `doctor` 环境自检不再将未装 `version.dll` 视为异常缺陷，改为直观汇报「原生免 TUN 三通道注入（零 DLL 注入，IDE 2.10+ 原生直连）」；
  - 同步更新 `Cargo.toml`、`Release/update.json`、版本徽标与 `README.md`，版本号升至 `v1.3.14`。

## [1.3.13] - 2026-12-08

### 取消升级备份残留、强制归口 projects 目录并升级双项目列表切换
- **彻底取消 IDE 升级后残留的 `data/_upgrade_backup` 备份 (`src/upgrade.rs`, `src/bootstrap.rs`, `src/gui.rs`, `src/menu.rs`, `src/main.rs`, `assets/panel.html`)**：
  - **写入期瞬时保护 + 升级后零备份残留**：将替换内核期间的旧文件临时挪至 `data/cache/temp/_core_swap_*` 瞬时事务暂存区；若写盘期间出错仍可自动还原保护现有环境；**一旦新版内核全部写入完成，立即销毁瞬时暂存区并顺手清理历史遗留的 `data/_upgrade_backup/`**，绝不在磁盘留下数百 MB 无用备份；
  - **界面与入口精简**：移除 Tab 3 中已无意义的「↩ 秒级回滚旧版本」按钮、后端 `rollback_upgrade` 动作以及终端菜单旧项，保留一键清理老版本遗留快照的兼容扫描入口。
- **自动确保 `projects` 目录存在并强制新建项目归口 (`src/bootstrap.rs`, `src/launch.rs`, `src/main.rs`)**：
  - 程序每次检测与启动时（严守空目录不提前建目录原则，仅在 IDE 环境已就绪时）自动检测当前目录下是否存在 `projects/` 文件夹，缺失则立即自动新建；
  - **IDE 级原生路径锁死**：自动合并更新 `data/user-data/User/settings.json` 中的 `files.dialog.defaultPath` 与 `git.defaultCloneDirectory`，精准锁定至当前便携 `<根目录>\projects`（完整保留用户已有主题、字体等个性化配置，并兼容 U 盘跨盘符自动刷新）；
  - **面板新建项目强制归口**：新增 `create_project_in_projects_dir` 后端校验与安全创建引擎（防路径穿越与非法字符），确保通过面板新建的所有项目均强制存放在 `projects/` 目录下。
- **Tab 1「项目并行多开」升级为双分区切换胶囊 (`assets/panel.html`, `src/gui.rs`, `src/launch.rs`)**：
  - **默认展示「🕒 最近打开」列表**：以只读模式安全查询 IDE `state.vscdb`（`history.recentlyOpenedPathsList`）与 `storage.json`，完美支持 UTF-8 中文路径与空格解码，合并当前会话刚打开/新建的项目实时置顶，一键多开独立窗口；
  - **一键切换「📁 projects 目录」列表**：实时扫描并展示当前便携 `projects/` 目录内的全部直属项目，并显示双列表实时项目计数徽标；
  - **「➕ 新建项目」快捷弹窗**：点击右上角即可在 `projects/` 下秒建项目文件夹并立即多开新窗口开工。
- **单元测试扩充与版本同步**：
  - 新增 `ensures_projects_dir_and_locks_ide_default_paths`、`decodes_file_uri_with_chinese_and_spaces`、`lists_recent_projects_from_state_vscdb_and_creates_project_safely` 并更新升级零残留断言，版本号同步升级至 `v1.3.13`。

## [1.3.12] - 2026-11-22

### 全自动物理强闭遥测、升级心跳检测引擎与 innounp 组件新版探测加固
- **程序绿化与每次启动时全自动物理强关数据遥测 (`src/bootstrap.rs`, `src/main.rs`, `src/launch.rs`)**：
  - **三重物理封死防御架构**：彻底关闭 VS Code、Chromium 底座与 Google Antigravity AI 账户专有层的所有数据遥测通道；
    1. **Chromium 崩溃上报锁定**：`data/argv.json` 强制锁定 `"enable-crash-reporter": false`；
    2. **VS Code 编辑器遥测锁定**：`data/user-data/User/settings.json` 强制锁定 `"telemetry.telemetryLevel": "off"`；
    3. **Antigravity AI 账户遥测锁定**：`data/profile/.gemini/config/config.json` 的 `userSettings` 字典内强制锁定 `"telemetryEnabled": false`；
  - **启动主动安全巡检 (Active Telemetry Defense)**：在 `main()` 启动入口与 `launch_ide()` 拉起 IDE 进程前一刻主动巡检，即使用户在 IDE 运行过程中手动在设置面板勾选开启 `Enable Telemetry`，下次由 AideRun 启动时也会被立即物理覆写关闭。
- **启动器自升级改造为无感定时心跳检测 (`assets/panel.html`, `src/gui.rs`)**：
  - **界面移除手动检查按钮**：彻底移除 Tab 3 卡片右侧冗余的 `🔍 检查自身` (`#btn-check-self-update`) 按钮，视觉更清爽大气；
  - **后台静默心跳机制**：首发延时 1.2 秒检测，并在前端挂载 60 秒定时心跳 (`heartbeat: true`)，完全静默轮询 GitHub 最新版本，不抢占或覆盖底部状态栏文本；
  - **即时激活升级动作**：一旦心跳探知到新版本，`⚡ 无感热替换升级` 按钮自动点亮解除禁用并展示流光动画，右下角浮动提示徽标同步浮现。
- **修复并加固 `innounp-2` 组件新版检测假死为“待检测”问题 (`src/toolbox.rs`)**：
  - **根因消除**：上游仓库 `jrathlev/InnoUnpacker-Windows-GUI` 最新提交仅写为 `"Update innounp-2.zip"`，缺乏版本号导致单一 Commit 提取失败；
  - **三重锁定引擎**：优先直读 `innounp-2/readme.md` 提取官方权威下载版本号（当前最新 `2.71.4`，且免除 API 速率限制），辅以多级提交回溯与保底稳定版本，彻底消灭“待检测”假死，准确识别本地 2.71.3 与官方 2.71.4 之间的升级差。
- **部署日志与文案全面核对校准 (`src/bootstrap.rs`)**：
  - 将后台部署日志中残留的“AI 编程前沿增强套件三合一”文案彻底同步校正为“AI 编程超级增强套件 (四大金刚 4合1)”。
- **版本全面升级至 v1.3.12**：
  - 同步更新 `Cargo.toml`、`Release/update.json`、`README.md` 与状态栏版本标识。

## [1.3.11] - 2026-11-19

### 修复 SOCKS5 代理导致 Node.js Undici 崩溃与 IDE 视图加载失败
- **修复 SOCKS5 代理注入引发的 Node.js Undici 致命异常 (`src/env.rs`, `src/proxy.rs`)**：
  - **根因消除**：Node.js 18+ 内置 HTTP 客户端 Undici（驱动 Antigravity IDE 内部自动更新与视图加载的 `fetch`）严格要求 `HTTP_PROXY` 与 `HTTPS_PROXY` 环境变量必须以 `http://` 或 `https://` 开头。当用户配置或本地系统探测到 SOCKS5 代理（如 v2rayN `10808` 端口）时，原逻辑向其注入了 `socks5://...`，导致 Undici 抛出硬中断错误：`Invalid URL protocol: the URL must start with 'http:' or 'https:'. (UND_ERR_INVALID_ARG)`，进而造成 IDE 启动时中心视图和 AI 智能体侧边栏报 `Couldn't load this view` 崩溃卡死；
  - **严格协议分流重构**：
    - `valid_http_proxy_url`：仅当代理协议为纯正 `http` 或 `https` 时才生成并向子进程注入 `HTTP_PROXY` / `HTTPS_PROXY` / `http_proxy` / `https_proxy`；
    - 若为 SOCKS5 协议，坚决不向 Node.js 暴露非法的 `socks5://` HTTP 代理变量，彻底消除 Undici 崩溃根源；
    - SOCKS 协议正常通过 `ALL_PROXY` / `all_proxy` 注入，保障 Git、Curl、Cargo、Rustup 等原生支持 SOCKS5 的命令行工具依然享有极速网络加速；
    - 便携版根目录的 `antigravity-proxy` (`version.dll`) 会在 Winsock 核心层自动透明劫持 `node.exe` 与 `Antigravity IDE.exe` 的网络流量并转交 SOCKS5 代理，实现 100% 秒级连通且绝不报错。
- **单元测试扩充验证**：
  - 新增 `socks5_proxy_does_not_inject_http_proxy_avoiding_undici_crash` 与 `http_proxy_injects_http_and_https_proxy_normally` 单元测试，全量 32 项单元测试高标准全绿通过。
- **版本全面升级至 v1.3.11**：
  - 同步更新 `Cargo.toml`、`Release/update.json`、`README.md` 与状态栏版本标识。

## [1.3.10] - 2026-11-15

### AI 编程套件全面升级为四大金刚四合一超级增强套件
- **全新部署界面卡片全面扩充与四大套件详解 (`assets/preboot.html`)**：
  - 升级第 3 张卡片为 **「部署 AI 编程超级增强套件 (四大金刚 4合1)」** 并挂载 `4 大前沿套件` 醒目徽章；
  - 充分利用界面宽裕空间，逐条清晰呈现 4 大前沿套件的核心价值：
    1. **Modern Web Guidance**：Google 官方 Web 规范真理库，杜绝过时前端废弃代码与陈旧写法；
    2. **Context7**：全语言第三方库最新官方权威文档实时注入，彻底终结新版 API 幻觉；
    3. **Chrome DevTools**：Google 官方浏览器底层自动化操控、网络捕获与性能排错调试套件；
    4. **Native Swarm**：多智能体蜂群并行协同引擎，支持多 Agent 任务拆解与多重视角交叉复核。
- **全组件管理面板按钮升级与多行悬浮浮动 Tooltip (`assets/panel.html`)**：
  - 工具栏按钮文案统一标明为 `✨ 安装 AI 编程超级增强套件 (4合1)` 与 `✓ AI 编程超级增强套件 (4合1) (点击更新)`；
  - 鼠标移动到按钮上方时，自动触发多行浮动 Tooltip，悬浮清晰列出四大前沿套件明细与交互操作提示。
- **后端探测与原子化注册支持四大插件 (`src/bootstrap.rs`, `src/gui.rs`)**：
  - `deploy_agent_dev_kit` 部署流水线自动原子化注册与激活全部四大插件（`modern-web-guidance-plugin`、`context7`、`chrome-devtools-plugin`、`swarm`）；
  - `is_agent_dev_kit_installed` 函数实现四合一全量状态精准校验。
- **版本全面升级至 v1.3.10**：
  - 同步更新 `Cargo.toml`、`Release/update.json`、`README.md` 与控制台状态栏标识。
- **说明文档与技能全景深度同步 (`README.md`)**：
  - 增设四大金刚套件专属技能与架构全景明细表，详细列出包含的 9 项专业 Skills、目录标识与官方核心价值。

## [1.3.9] - 2026-11-15

### 全组件管理新增 AI 编程超级增强套件一键部署与更新
- **全组件管理平台增设前沿套件控制按钮 (`assets/panel.html`)**：
  - 在「零软链接便携组件综合管理平台 (`tools/portable`)」头部操作区新增 **「AI 编程超级增强套件」** 水晶磨砂高透拟态控制按钮；
  - 方便已有便携环境的老用户无需重新全新部署，即可在主面板内一键激活 Modern Web Guidance、Context7 与 Chrome DevTools 前沿三合一套件。
- **智能状态感知与动态交互反馈**：
  - **未安装或未完整激活时**：展示高亮流光蓝绿水晶渐变风格 `✨ 安装 AI 编程超级增强套件`，鼠标悬浮带柔和辉光动效；
  - **已安装激活就绪时**：自动识别为就绪态，展示翡翠晶莹微透风格 `✓ AI 编程超级增强套件 (点击更新)`，悬浮提示完备就绪信息，点击可一键重新同步并刷新最新规则与配置；
  - **部署中防重点击**：点击后立即置灰禁用并显示 `⏳ 正在部署套件...`，后台线程完成后实时刷新状态。
- **后端智能体就绪探测与原子化部署链路 (`src/bootstrap.rs`, `src/gui.rs`)**：
  - 新增 `is_agent_dev_kit_installed` 检测函数，精确校验 `SKILL.md` 文件存在性与 `config.json` 中 `modern-web-guidance-plugin`、`context7`、`chrome-devtools-plugin` 三大插件的激活状态；
  - 在 IPC 通信引擎中新增 `deploy_agent_suite` 处理线程，后台异步执行部署并即时推送状态总线。
- **版本全面升级至 v1.3.9**：
  - 同步更新 `Cargo.toml`、`Release/update.json`、`README.md` 与状态栏版本标识。

## [1.3.8] - 2026-11-15

### 首次部署界面新增 AI 编程前沿增强套件 (三合一智能体知识库)
- **首次部署选项组扩充为经典“三剑客”结构 (`assets/preboot.html`)**：
  - 新增第 3 张水晶磨砂高透选项卡片：**「部署 AI 编程前沿增强套件 (Modern Web + Context7 + DevTools)」**，默认保持勾选；
  - 选项卡片右侧挂载精致圆角磨砂 GitHub 图标按钮，直接调起系统默认浏览器访问 [GoogleChrome/modern-web-guidance](https://github.com/GoogleChrome/modern-web-guidance) 官方开源仓库。
- **三合一智能体知识库静默部署与原子化注册 (`src/bootstrap.rs`)**：
  - 自动在 `.gemini/config/plugins/` 目录中释放 `Modern Web Guidance` 插件包架构与原生核心技能 `SKILL.md`；
  - 自动原子化合并写入 `.gemini/config/config.json`，一键激活三大高价值插件：
    1. `modern-web-guidance-plugin`：Google 现代 Web 平台标准规范与代码现代性审计知识库；
    2. `context7`：实时拉取第三方开源库最新官方版本文档与真实代码示例，杜绝过时 API 幻觉；
    3. `chrome-devtools-plugin`：Google Chrome 官方 DevTools 与自动化调试排错支持。
  - 首次启动即拥有开箱即用的最前沿 AI 编程规范与知识库。
- **IPC 与部署流程无缝衔接 (`src/preboot_gui.rs`)**：
  - 扩展 `DeployOptions` 支持 `deploy_agent_dev_kit` 状态传递与单元测试全绿覆盖。

## [1.3.7] - 2026-11-15

### 全新部署集成免 TUN 代理工具与内置官方简体中文语言包
- **首次便携部署界面新增高级能力卡片 (`assets/preboot.html`)**：
  - 在首次部署确认面板中新增两项水晶磨砂高透拟态选项卡片（默认均保持勾选），用户可按需自由选择集成能力。
- **集成免 TUN 强制代理工具 (antigravity-proxy v2.6.3)**：
  - 选项卡片右侧挂载精致圆角磨砂 GitHub 图标按钮，点击可直接调起系统默认浏览器访问 [yuaotian/antigravity-proxy](https://github.com/yuaotian/antigravity-proxy) 开源仓库。
  - 全新部署时自动下载 Releases 资产包，原地提取 `version.dll` 与 `config.json` 部署至 IDE 根目录，彻底免开 TUN 模式即可直连登录与进行 AI 对话。
  - 自动识别并同步 AideRun 探测到的本地代理主机与端口参数至 `config.json`，实现开箱即用。
- **集成官方简体中文语言包 (ms-ceintl.vscode-language-pack-zh-hans)**：
  - 自动从微软官方扩展源下载最新版内置语言包（VSIX），静默解压并注册至 `data/extensions/`。
  - 在 `extensions.json` 中配置 `"pinned": false` 并开启全局 `"extensions.autoUpdate": true`，与官方商店保持自动更新同步。
  - 锁定 `data/argv.json` 的 `"locale": "zh-cn"`，首次启动即为原生中文界面，无需任何外部 exe 外挂常驻。
- **启动器自升级版本同步升级为 v1.3.7**：
  - 全面更新 `Cargo.toml`、`Release/update.json`、`README.md` 与控制台状态栏标识，并编译生成正式 Release 二进制。

## [1.3.4] - 2026-11-14

### 垃圾清理双层重分类与三大核心资产死锁防护
- **去“打包”化与垃圾清理两级全新分类**：
  - 因程序已全面实现官方内核零注册表自动下载与一键本地便携化部署，彻底去除旧版“打包”历史概念，导航栏正式更名为 **「垃圾清理」**，全面划分为 **「日常清理」** 与 **「深度清理」** 两级体系。
- **三大核心受保护资产白名单绝对死锁**：
  - **账号与登录凭证**：严格保护 GitHub / Google 登录认证 Token、`settings.json` 与个人扩展配置，默认禁止清理。
  - **基础开发环境**：绝对锁定 IDE 官方程序本体、Rust 编译工具链（`.rustup`）、便携 Git 与环境工具（`tools/`）及已装插件库，绝不误删。
  - **各工程 AI 会话记录**：绝对保护 `data/profile/.gemini/*/conversations/*.db`，保留历次工程与 AI 交互的完整上下文记录。
- **AI 助手暂存工程与全量调试长日志自动深度瘦身**：
  - 自动识别并深度清理 `brain/*/scratch`（AI 临时工程包、测试压缩包等中间产物，约 **442 MB**）与 `brain/*/.system_generated/logs`（全量调试长日志，约 **369 MB**），连同升级备份与多语言依赖缓存一键释放数 GB 磁盘空间。
- **高危选项二次确认强提醒机制**：
  - 在深度清理弹窗中增设高危独立复选框（重置账号登录态、清空各工程 AI 会话库），若用户主动勾选，强制触发全屏高危红色二次强提醒弹窗，二次确认后方可执行。
- **检测与升级联动自动触发**：
  - 切换到「检测与升级」标签时，同时自动联网检测 Google 官方 IDE 内核与 AideRun 启动器自身的 GitHub 最新版本，无需手动再点「检查自身」；启动就绪 1.2 秒后后台静默预检。

## [1.3.3] - 2026-11-14

### 清理与打包深度升级（方案 A）
- **打包前彻底清理纳入 IDE 升级历史备份 (`data/_upgrade_backup`)**：
  - 在「打包前彻底清理」扫描与执行链路中自动识别历史跨版本升级留下的全量备份目录（`data/_upgrade_backup`），打包前一键清除，释放约 **910 MB** 冗余磁盘空间。
- **打包前彻底清理纳入 C# / .NET NuGet 全局与下载缓存**：
  - 新增对 `data/profile/.nuget`（NuGet 全局包库）与 `data/profile/AppData/Local/NuGet/v3-cache`（NuGet HTTP 下载响应缓存）的自动扫描与清理，彻底解决 C# 开发编译后遗留数以 G 计依赖缓存的问题，释放约 **1.55 GB** 空间。
- **控制台与自我更新版本同步升级为 v1.3.3**：
  - 更新底层版本号、主界面状态栏标识及 `Release/update.json` 自动更新清单。
  - 补充针对新版打包清理项的自动化单元测试 `pack_only_cleans_upgrade_backup_and_nuget_caches`。

## [1.3.2] - 2026-11-12

### 界面与交互优化
- **窗口尺度与字体大气化重构（`1120×700`）**：
  - 将主控制台及全部启动前置引导子窗口（代理检测配置窗、便携环境确认与下载部署窗）统一扩展并锁定为 **`1120×700`** 逻辑尺寸，共享居中定位函数，子窗口切换到主控制台原地无缝衔接。
  - 全面放大顶栏、导航胶囊、卡片标题、键值列表、输入框、按钮、表格行及状态栏字号与内边距，视觉更加舒展大气。
- **主菜单名称调整**：
  - 顶部导航与托盘对应文案正式更名为：**`启动与多开`**、**`清理与打包`**、**`检测与升级`**、**`全组件管理`**。
- **修复代理配置子窗口「测试连接并继续」按钮丢失与亮青色背景异常**：
  - 修复 [`assets/preboot.html`](assets/preboot.html) 将 WPF `#AARRGGBB` 写法误用于 WebView2 CSS（导致 `#0DFFFFFF` / `#18FFFFFF` 被 Chromium 按 `#RRGGBBAA` 解析为不透明亮青色块）的问题，统一修正为标准 `rgba(255, 255, 255, ...)` 极微雾白磨砂质感。
  - 采用三段式弹性纵向向导布局，使中间卡片区独立承接内容溢出的滚动，底部操作栏（`退出`、`✓ 测试连接并继续` 及环境部署页面的 `否` / `是，立即下载部署`）永久锚定在底栏可见区，彻底消除按钮被高度溢出裁切的问题。
- **单行智能代理识别与一键网络环境检测（极简交互升级）**：
  - 移除前置代理子窗口的独立协议下拉框与端口输入框，升级为**单行全格式代理输入框**与**`🔍 自动检测当前网络`**按钮：支持直接粘贴 `http(s)/socks4/socks5` URL、`ip:port:user:pass`、`user:pass@ip:port`、Windows 系统代理串或含账密键值对文本，实时离线识别**服务器地址、端口、协议类型、用户名与密码**并渲染脱敏标识胶囊。
  - 若粘贴的代理串未指定协议头，测试阶段自动按 HTTP 与 SOCKS5 双协议候选探测并锁定真实可用协议；含用户名/密码时安全透传 `--proxy-user` 并在配置落盘与界面展示中自动打码脱敏。
  - 点击「自动检测当前网络」可自动探测系统代理、环境变量、常见本地代理端口及 TUN 直连状态并自动回填到输入框或直接放行。
- **前置引导双子窗口新增双处 GitHub 仓库入口 & 说明文档完善**：
  - 在前置网络代理配置与便携环境部署确认两个子窗口的顶部标题栏（`✕` 左侧）与右下角同时新增 GitHub 仓库一键直达图标按钮。
- **跨盘符零感知自愈引擎（U 盘即插即用完全体，`src/relocate.rs`）**：
  - 新增 [`relocate`](src/relocate.rs) 模块并在 [`ToolchainConfig`](src/config.rs) 中默认开启 `auto_heal_relocate = true`。当 U 盘更换电脑导致盘符变更或目录迁移时，首次启动自动感知 `data/.portable_root`（支持脱敏分发后 `.portable_root` 缺失时自动回溯探测历史路径）并在启动 IDE / 控制台前自动修复：
    - 四形态前缀精准重写（原生反斜杠、JSON 双反斜杠、正斜杠、VS Code `file:///x%3A/...` 编码 URI，兼顾目录与盘根目录互迁不出现双斜杠）。
    - 自动重写 `data/extensions/extensions.json`、`storage.json`、`workspaceStorage/*/workspace.json`、`.gitconfig`、`settings.json`、`mcp_config.json` 与隔离分身实例路径；安全重写 `state.vscdb` 中 JSON/纯文本条目并严格规避二进制 Protobuf 记录；若存在 `tools/scoop` 同步联动自愈。
    - 全程 JSON 解析校验 + 写临时文件原子替换 + `cache/_relocate_backup/` 快照自动回滚保护，零变更时毫秒级跳过；同步新增 `AideRun.exe relocate [--force]` 命令与 `doctor` 检查项。
- **清理策略交互精简与子窗口提示卡片护眼配色**：
  - 移除「启动与多开」页左下角易混淆的「静默启动退出后自动轻度清理」复选框（配置文件仍向后兼容旧 `auto_clean_on_exit` 字段），统一由「清理与打包」页的 **「程序智能清理」** 接管全场景退出清理与定时阈值清理。
  - 为前置引导子窗口的提示卡片（便携环境部署询问/取消页及代理检测提示卡片）增加柔和淡云灰半透明磨砂底色与内嵌路径条描边，彻底改善透字感、提升阅读舒适度与视觉焦点。
- **标题栏窗口控制按钮矢量美化与文档截图完善**：
  - 将主面板（[`assets/panel.html`](assets/panel.html)）右上角隐藏至托盘/退出按钮与前置引导子窗口（[`assets/preboot.html`](assets/preboot.html)）关闭按钮的文本字符（`—`、`×`、`✕`）全量替换为等线宽 `1.75px` 圆角端帽的对称 SVG 矢量图标，并统一为 `32×32` 精致高光玻璃底座，高分屏与悬停质感显著提升。
  - 在 [`README.md`](README.md) 中接入 `jpg/` 目录全部 5 张实机高清截图，补充「界面实景预览」主图与 2×2 核心功能画廊展示。
- **说明文档完善**：
  - 在 [`README.md`](README.md) 保留原有核心定位副标题的同时融入「集 Antigravity IDE 自动下载、便携部署、日常清理、全组件管理于一体的工具」定位描述，并补充跨盘符零感知自愈说明、徽章、窗口尺寸及「意见反馈与技术支持」联系方式（微信、Telegram、官方网站及 GitHub Issues）。

## [1.3.1] - 2026-11-12

### 新增与改进
- **AideRun 启动器自身无感检测与影子热升级**：
  - 新增 [`self_update`](src/self_update.rs) 模块与 [`Release/update.json`](Release/update.json) 版本清单，启动面板后在后台静默检查 GitHub 远端版本（支持直连代理及 `ghproxy.net` / `raw.kkgithub.com` 多源镜像回退），并在“检测与升级”页增加手动检测与升级横条。
  - 检测到新版本后，底部状态栏右侧自动亮起呼吸闪烁提示按钮（`🚀 发现新版 · 点击无感升级`），下载新版至 `.new` 并校验 Windows `MZ` PE 文件头合法性后执行 `.old` 影子热替换（失败自动回滚）。
  - 针对带托盘单实例保护的特性新增 `--wait-pid` 重启衔接参数：新版等待旧进程彻底释放窗口句柄并清理 `.old` 后无缝启动呈现，杜绝单实例检测误拦截。
- **右下角 GitHub 仓库直达入口**：
  - 控制台状态栏右下角新增 GitHub Octocat 图标按钮，点击直接调用系统浏览器打开 [`ZhangSir9901/AideRun`](https://github.com/ZhangSir9901/AideRun)。
- **项目文档升级**：
  - 参考同系列项目结构全面改写 [`README.md`](README.md)，补充徽章展示、功能全景与发行维护说明。

## [1.3.0] - 2026-11-12

### 新增与改进
- **启动前置双引导子窗口架构**：
  - **独立窗口一（网络代理自检与配置，`480x410`）**：GUI 启动前无副作用并发扫描常见 Windows 代理软件本地端口（Clash `7890`/`7897`、v2rayN `10809`/`10808`、Shadowsocks `1080`、NekoBox `2080`、Hiddify 等）与系统代理/TUN 直连状态并实测 Google 连通性；检测通过则静默进入下一环节，未通过则弹出水晶玻璃拟态子窗口支持客户端预设快速填入、粘贴完整代理 URL、手动填写端口与实时连通验证。
  - **独立窗口二（便携环境识别与官方一键部署，`500x360`）**：网络就绪后无侵入检测当前目录是否存在 Antigravity IDE 环境。若已有便携环境（或待解包官方单文件安装包）则直接进入主面板；若缺失 IDE（如仅存在单个 `AideRun.exe`）则弹出明确中文确认提示（“是，立即下载部署” / “否”）：选择“是”则在子窗口内实时显示下载进度、体积与速率并从官网零注册表解包全套便携环境后自动进入主控制台；选择“否”则提示“请把程序放在你需要部署的目录再次运行”并在当前目录零残留文件/文件夹的状态下安全退出。
- **Pre-boot 零污染隔离**：前置子窗口的 WebView2 临时缓存完全隔离于 `%TEMP%\AideRun_preboot_<pid>`，用户点击“否”退出前不在程序所在目录生成 `data/`、`projects/` 等任何目录，且退出或进入主面板时自动清理临时上下文。
- **静默进度下载器**：新增 `net::download_file_with_progress` 与 `net::probe_content_length`，GUI 宿主环境下自动抑制控制台窗口闪烁。
- **环境隔离加固**：`env::build_isolated_env` 补充注入 `HOMEDRIVE` 与 `HOMEPATH` 指向 `data/profile` 分区与相对目录，进一步杜绝部分 Node/Electron/CLI 工具回退探测系统 `%HOMEDRIVE%%HOMEPATH%`。

## [1.2.1] - 2026-11-12

### 优化与清理
- **遗留旧脚本与 Scoop 彻底退场（方案 A 完备收口）**：
  - 移除根目录旧版 `Start-Portable.vbs`、`Antigravity-Portable.bat`、`Manage-Tools.bat`、`Clean-Cache.bat`、`Clean-Account-For-Packaging.bat` 与 `tools/clean_account.py`，并清理历史遗留的 `tools/scoop` 目录。
  - 在 `paths::ensure_skeleton` 中同步预置 `data/profile/npm-global`，配合 `NPM_CONFIG_PREFIX` / `npm_config_prefix` 实现 Node.js 全局包的跨盘符纯绿隔离。
- **版本号展示位置调整**：
  - 移除窗口左上角标题旁的版本徽标，统一移动至程序窗口右下角状态栏清晰呈现（如 `AideRun v1.2.1 · IDE v2.6.0 · 右键托盘多开`）。
- **「Win检测升级」按钮激活条件精细化**：
  - 将「一键在线无痕升级」主按钮设为默认禁用；仅当**自动检测到官方 Win 版本号严格高于当前本地版本**，或**手动通过文件选择器选定本地安装包（`.exe` / `.zip`）**后才会激活该按钮。
  - 升级或秒级回滚完成后自动重算版本缓存并同步按钮禁用/激活状态，避免无意义重复触发。
- **「组件管理」新增新手开发场景一键预设**：
  - 新增 `全能开发推荐 (全部5项)`、`Python / AI (uv+Git)`、`前端全栈 (Node+Git)`、`基础装机 (解包+Git)` 四组快捷预设，自动跳过已就绪最新组件并按序安装/升级缺失项，实时刷新列表进度。

## [1.2.0] - 2026-11-12

### 稳定性修复与架构重构
- **防静默闪退保护体系**：
  - 将 Release 编译策略由 `panic = "abort"` 调整为可捕获恢复的 `unwind` 模式，并在程序入口注册全局 Panic 崩溃钩子（`data/cache/logs/panic.log` + Win32 异常详情弹窗），彻底消除无日志静默退出现象。
  - 修复清理引擎在控制面板运行期误删 `data/cache/webview2`（当前 `msedgewebview2.exe` 运行目录）的隐患：面板端扫描与清理强制跳过运行中 WebView2 数据目录。
  - 消除事件引擎与后台工作线程中的所有 `.lock().unwrap()` 及并发重入冲突，新增任务互斥护盾与 `catch_unwind` 线程隔离，拦截非预期新窗跳转。
- **「清理与打包」标签页重构**：
  - 全量改版为**实时垃圾组成明细表**（按空间降序展示各项名称、日常/打包归类、相对路径与文件占用），清晰掌握垃圾构成。
  - 整合操作为**两大按钮**：`一键清理日常垃圾（推荐）` 与 `打包之前彻底清理`（点击弹出轻量磨砂确认窗，可选是否同步执行账号与对话隐私脱敏，防止日常误删登录态）。
  - 新增并持久化 **`程序智能清理`** 复选项（写入 `data/launcher.toml`）：勾选后在 IDE 主进程退出后、或启动发现日常垃圾超过阈值时后台静默清理未锁定日常缓存。
- **「Win检测升级」标签页精简**：
  - 移除多余的手动「检测 Win 官方新版」按钮，改为**首次切换至本标签页时自动检测**，并在当次运行 `AideRun.exe` 生命周期内复用该单次检测结果，不重复发起网络请求。
  - 剔除版本号后缀冗余构建号显示，只保留清晰直观的本地/官方最新版本号对比。
- **「组件管理」综合平台重塑（彻底去除 Scoop）**：
  - 从面板 UI、体检报告与清理清单中彻底移除全部 Scoop 状态胶囊、按钮与文案。
  - 升级为原生零软链接**便携组件综合管理平台**：集中展示 `innounp-2`、`uv`、`7-Zip`、`MinGit`、`Node.js LTS` 及自定义组件的**安装状态**、**实时本地版本号**、**官方最新版本**与**升级状态（已是最新 / 可升级 / 待安装）**，支持一键安装、升级、卸载与可视化添加自定义组件。

## [1.1.0] - 2026-11-12

### 新增与升级
- **水晶磨砂玻璃拟态启动面板 (`860×560` + 系统托盘守护)**：
  - 基于原生 `tao + wry (Edge WebView2) + tray-icon` 构建轻量零外部依赖启动台；双击 `AideRun.exe` 默认打开紧凑半透明大圆角控制面板，点击启动 IDE 后自动最小化至系统托盘（右键托盘菜单支持快速启动、项目多开、便携 PowerShell、检测 Win 更新与退出）；保留 `--silent` 直启及拖放文件夹直启。
  - 实现 50ms 后台驱动的 HSL 360° 七彩呼吸极光引擎（步长 0.35°、饱和度 52%、亮度 85%），严格遵循 20px 外圆角、#0DFFFFFF 磨砂卡片与 #1A252F 高对比深冷灰字体。
  - WebView2 运行缓存强制重定向隔离至 `data/cache/webview2`，绝不污染宿主机系统盘 `AppData`，并纳入深度清理项。
- **官方品牌图标全链路嵌入**：
  - 拉取官方 `antigravity-icon__full-color.svg`，生成多分辨率透明 `app.ico`（16~256px）及高清 RGBA 图标，通过 `build.rs` 与 `embed-resource` 无缝应用到 EXE 文件图标、窗口/任务栏图标、系统托盘图标、桌面快捷方式及面板顶部 Brand Logo。
- **并行多开与分身隔离引擎**：
  - 支持一键扫描 `projects/` 目录并通过 `--new-window` 同配置并行开启多个项目窗口；同时支持原生地创建与拉起 `data/instances/<分身名>/` 完全隔离的多账号/多配置 IDE 实例（可选共享扩展库）。
- **升级解包器切换为 `innounp-2` & 仅限 Win 平台检测**：
  - `check-update` 严格核验 `windows-x64/Antigravity%20IDE.exe` 官方分发链路可达性，屏蔽非 Windows 平台干扰条目。
  - 安装包零注册表解包引擎由 `innoextract 1.9` 切换为 `innounp-2`（原生支持 Inno Setup 6.4+ 最新安装包结构，保留 `innoextract` 与 `7zip` 作为兼容备选）。

## [1.0.0] - 2026-11-12

### 新增功能
- **极简单文件启动器 (`AideRun.exe`)**：基于 Rust 原生静态编译（启用 `+crt-static`），单文件运行无外部运行库依赖，统一替代原 `Start-Portable.vbs`、4 个 `.bat` 工具脚本与 `tools/clean_account.py`。
- **空目录自动部署便携环境 (`bootstrap`)**：当检测到目录中尚未建立便携结构（例如只有 `AideRun.exe` 与 `Antigravity IDE.exe`）时，自动构建全套 `data/`、`projects/`、`tools/` 隔离结构与默认 `zh-cn` 便携配置；若检测到 `Antigravity IDE.exe` 为官方单文件 Inno Setup 安装包，支持直接无痕解包就绪（零注册表）。
- **静默启动与全隔离环境注入**：双击无黑框闪屏启动；完整接管 `USERPROFILE`、`HOME`、`APPDATA`、`LOCALAPPDATA`、`TEMP`、`TMP`、`CARGO_HOME`、`RUSTUP_HOME`、`PIP_CACHE_DIR`、`UV_CACHE_DIR`、`NPM_CONFIG_CACHE`、`GOPATH`、`GOCACHE` 等路径；默认追加 `--disable-gpu-disk-cache`；默认不在宿主机桌面生成残留快捷方式（按需通过 `shortcut` 命令创建）。
- **只读系统代理同步**：只读探测 Windows 代理设置，使用标准 JSON 解析同步更新 `config.json`，不写注册表、不破坏原有配置键。
- **官方新版检测与无痕升级 (`check-update` / `upgrade`)**：支持从 `https://antigravity.google/download`、`https://antigravity.google/releases` 及官方发布接口自动检测最新版本；支持对官方单文件安装包进行零注册表解包与内核原子替换，严格保护 `data/`、`projects/`、`tools/`、`version.dll`、`config.json` 与 `AideRun.exe`，支持快照回滚 (`--rollback`)。
- **双模便携工具链 (`tools`)**：自动修复 `tools/scoop` 跨盘符移动导致的 Junction 与 `.shim` 绝对路径失效（在 exFAT/FAT32 非 NTFS 磁盘上自动降级直挂版本号目录）；同时支持零软链接原生绿色便携组件下载与自定义配置。
- **智能进程互斥清理与原生 SQLite 脱敏 (`clean` / `sanitize`)**：精准检测当前便携目录进程占用；支持 `light`、`deep`、`all` 分级清理与 `--dry-run` 体积统计；内置 SQLite 引擎原生脱敏打包，彻底清理账号凭据、对话历史、通知冗余并压缩数据库，完整保留简体中文与免权限设置 (`agentPreferences`)。

