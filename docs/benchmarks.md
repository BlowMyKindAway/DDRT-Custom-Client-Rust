# Memory and footprint (upstream baseline)

All numbers below were measured on the upstream codebase on the same Windows machine using `GetProcessMemoryInfo`, `VirtualQueryEx` and
`Win32_PerfRawData_PerfProc_Process.WorkingSetPrivate`. Windows Task Manager displays binary `MiB` labeled as "MB".
Both replay and real multi-server account figures are shown separately below with no `SetProcessWorkingSetSize(-1, -1)`
trimming.

**1. Real multi-server account (19 servers, 901 channels, ~19k member rows, untrimmed `MiB`):**

| Stage | 0 plugins (PWS) | 0 plugins (Commit / Heap) | 155 plugins enabled (PWS) | 155 plugins (Commit / Heap) |
| - | -: | -: | -: | -: |
| Fresh start (1 channel) | **62.0 MiB** *(was 72.2)* | 120.6 / 27.3 MiB | **73.7 MiB** *(was 83.5)* | 136.1 / 33.1 MiB |
| Active browse (4 photo channels) | **60.7 MiB** *(was 93.2, -35%)* | 125.0 / 21.7 MiB | **85.7 MiB** *(was 137.4, -38%)* | 156.9 / 50.4 MiB |
| Live Shop open (peak screen) | 114.4 MiB *(was 121.5)* | 192.2 / 61.8 MiB | 136.4 MiB *(was 199.8, -32%)* | 220.0 / 93.5 MiB |
| After Shop + Discover | **76.4 MiB** *(was 116.9, -35%)* | 140.1 / 36.5 MiB | **92.6 MiB** *(was 173.8, -47%)* | 180.3 / 63.0 MiB |
| Idle 30 s | **66.1 MiB** *(was 95.2, -31%)* | 134.7 / 34.5 MiB | **80.2 MiB** *(was 143.1, -44%)* | 154.7 / 49.1 MiB |
| Unfocused | **65.3 MiB** *(was 90.4, -28%)* | 131.3 / 30.7 MiB | **82.1 MiB** *(was 136.8, -40%)* | 151.6 / 45.0 MiB |
| Session peak commit | - | **297.4 MiB** *(was 375.4)* | - | **312.2 MiB** *(was 457.2, -32%)* |

**2. Recorded account replay (0 plugins, focused, untrimmed):**

| Client | Private Working Set | Private Commit (`PrivateUsage`) | `MEM_PRIVATE` | Peak Commit |
| - | -: | -: | -: | -: |
| **Upstream 0.5.0** (fresh start) | **30.9 MiB** *(32.4 MB)* | - | - | - |
| **Upstream 0.5.0** (post-browse idle) | **40.8 MiB** *(42.8 MB)* | **100.2 MiB** *(105.1 MB)* | **59.0 MiB** *(61.8 MB)* | **218.5 MiB** *(229.1 MB)* |
| **Discord Phoenix 2.0.2** (focused) | 74.7 MB | - | - | - |
| **Upstream before 0.5.0 memory work** | 97.0 MiB *(101.7 MB)* | 219.3 MiB *(230.0 MB)* | 176.2 MiB *(184.8 MB)* | 633.8 MiB *(664.6 MB)* |
| **Upstream 0.4** (focused) | 141.6 MB | - | - | - |

**3. Unauthenticated login screen (isolated `AppData`, 60 s open) and package size:**

| Metric | **Upstream 0.5.0** | **RustCord v0.4.45** *(tested locally)* |
| - | -: | -: |
| Installer (`.exe`) | ~44.7 MB *(42.6 MiB)* | **19.6 MB** |
| Unpacked `.exe` *(includes 7 MiB DeepFilterNet 3 model)* | 146.7 MB *(139.9 MiB)* | **48.5 MB** |
| Built-in plugins *(counted in source)* | **328** | 22 |
| First visible window *(warm / cold)* | **0.23 s** / 1.63 s | 0.74 s / **1.18 s** |
| Child processes on login | **0** *(native login)* | **7** `msedgewebview2.exe` *(266.2 to 268.7 MiB PWS, 365.5 to 367.1 MiB commit)* |
| Main process Private Working Set (60 s) | 46.5 MiB *(48.8 MB, untrimmed)* | 3.8 to 4.0 MiB *(calls `SetProcessWorkingSetSize(-1, -1)`)* |
| Main process `MEM_PRIVATE` (60 s, excl. children) | **64.4 MiB** *(67.5 MB)* | 78.5 MiB *(82.3 MB)* |
| Main process `PrivateUsage` commit (60 s, excl. children) | 105.7 MiB *(110.8 MB)* | **90.3 MiB** *(94.7 MB)* |
| **Total process-tree Private Working Set (60 s)** | **46.5 MiB** *(48.8 MB)* | 270.1 to 272.5 MiB *(5.8x higher)* |
| **Total process-tree Commit (60 s)** | **105.7 MiB** *(110.8 MB)* | 455.8 to 457.4 MiB *(4.3x higher)* |

*(RustCord uses WebView2 for its login screen, captchas and embeds; its login WebView2 closes after sign-in. Logged-in RAM numbers for RustCord are omitted because it has no local replay server and this table only lists numbers measured directly on identical workloads.)*
