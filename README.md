# VaultTasks

옵시디언(Obsidian) 볼트에 흩어진 할 일(`- [ ]`)을 한곳에 모아 **바탕화면 위젯처럼** 보여 주는 데스크탑 앱입니다.
마감이 다가오면 알림을 띄우고, 테마와 투명도를 바꿀 수 있습니다. Windows, macOS, Linux 에서 같은 화면으로 동작합니다.

![할 일 목록 데모](docs/demo-main.gif)

- **모아 보기**: 볼트 안 모든 `.md` 파일의 체크박스를 읽어 오늘 / 다가옴 / 전체 / 날짜 없음 탭으로 나눠 보여 줍니다. 지남·오늘·내일·이번 주·나중으로 묶고, 마감 시각과 우선순위 순으로 정렬합니다.
- **옵시디언 형식 그대로**: [Tasks 플러그인](https://publish.obsidian.md/tasks/) 이모지(`📅 2026-12-24`, `⏫`, `🔁 every week` …)와 [Dataview](https://blacksmithgu.github.io/obsidian-dataview/) 인라인 필드(`[due:: 2026-12-24]`)를 둘 다 읽고 씁니다. 볼트를 다른 형식으로 바꾸지 않습니다.
- **위젯에서 바로 처리**: 체크하면 원본 파일의 그 줄이 `- [x] … ✅ 2026-12-17` 로 바뀝니다. 반복 할 일은 Tasks 플러그인처럼 다음 할 일을 위에 새로 만듭니다. 마감 바꾸기(오늘 / 내일 / 다음 주 / +7일 / 날짜·시간 지정 / 지우기), 새 할 일 추가, 글·우선순위 고치기, 삭제, 옵시디언에서 그 파일 열기.
- **마감 알림**: 며칠 전·당일 아침(기본 하루 전과 당일 09:00), 시각이 있는 할 일은 몇 분 전(기본 30분 전과 정각), 지난 할 일은 하루 한 번. OS 알림과 위젯 안 알림 띠, 소리를 함께 냅니다.
- **모양**: 테마 7종(시스템·라이트·다크·미드나잇·오로라·페이퍼·포레스트), 강조 색, 투명도 20~100%, 글자 크기, 촘촘하게 보기. 머리줄을 두 번 누르면 한 줄로 접힙니다(가장 급한 할 일이 보임).
- **창**: 항상 위 / 보통 / 바탕화면에(항상 아래), 작업 표시줄에서 숨기기, 로그인할 때 시작, 닫으면 트레이로. 창 위치와 크기를 기억합니다.
- **자동 갱신**: 볼트 폴더를 감시해 옵시디언에서 고친 내용이 1~2초 안에 위젯에 반영됩니다. 바뀐 파일만 다시 읽습니다.
- 한국어 / English. 네트워크를 쓰지 않습니다(옵시디언 열기는 `obsidian://` 링크). 같은 엔진을 쓰는 CLI `vaulttasks-cli` 포함.

### 화면 동작

**할 일 추가**: `+` 또는 `Ctrl+N`. 마감 날짜·시간·우선순위를 정하고 Enter. 설정한 파일(기본 `Inbox.md`, `Daily/{{date}}.md` 같은 틀 가능) 끝에 한 줄 추가합니다.

![할 일 추가 데모](docs/demo-add.gif)

**고치기·삭제**: 할 일에 마우스를 올리면 나오는 연필 버튼이나 글을 두 번 눌러 엽니다. 글과 우선순위를 바꾸면 그 줄의 날짜·반복 같은 필드는 그대로 두고 글만 바꿉니다(글 사이에 끼어 있던 필드는 글 뒤로 모읍니다). 삭제는 한 번 더 물은 뒤 원본 노트에서 그 줄만 지우고, 그 아래 들여쓴 하위 줄은 남깁니다.

![고치기·삭제 데모](docs/demo-edit.gif)

**마감 알림**: 시각이 된 할 일은 OS 알림과 함께 위젯 위쪽에 알림 띠가 뜹니다. 띠의 할 일을 누르면 목록에서 그 할 일을 찾아 줍니다.

![알림 데모](docs/demo-alert.gif)

**모양**: 테마와 투명도를 바꾸면 바로 반영되고, 머리줄을 두 번 누르면 한 줄로 접힙니다.

![모양 데모](docs/demo-appearance.gif)

## 읽는 형식

한 줄에 하나, 목록 기호(`-`, `*`, `+`, `1.`) 뒤의 `[ ]` 체크박스를 할 일로 봅니다. 들여쓴 하위 할 일도 읽습니다.
YAML 머리말(front matter)과 코드 블록(```` ``` ````, `~~~`) 안의 체크박스, 빈 할 일은 건너뜁니다.

| 뜻 | Tasks 이모지 | Dataview |
|---|---|---|
| 마감 | `📅 2026-12-24` (`📆` `🗓` 도 읽음) | `[due:: 2026-12-24]` 또는 `(due:: …)` |
| 마감 시각 (VaultTasks 확장) | `⏰ 15:00` | `[due:: 2026-12-24T15:00]` 또는 `[time:: 15:00]` |
| 예정 / 시작 / 만든 날 | `⏳` / `🛫` / `➕` | `scheduled::` / `start::` / `created::` |
| 완료 / 취소한 날 | `✅` / `❌` | `completion::` / `cancelled::` |
| 우선순위 | `🔺` 최상 `⏫` 높음 `🔼` 중간 `🔽` 낮음 `⏬` 최하 | `[priority:: high]` (highest, high, medium, low, lowest) |
| 반복 | `🔁 every week` | `[repeat:: every week]` |
| 상태 | `[ ]` 할 일, `[/]` 진행 중, `[x]` 완료, `[-]` 취소 (그 밖의 문자는 할 일로 봄) | 같음 |

- 마감이 없고 예정일(`⏳`)만 있으면 예정일을 기준으로 목록에 넣습니다(`⏳` 표시).
- `#태그` 를 읽고, 검색창에서 `#태그` 로 거를 수 있습니다. Tasks 플러그인의 **전역 필터**(예: `#task`)를 설정에 넣으면 그 태그가 있는 체크박스만 할 일로 봅니다.
- `⏰ 시각` 은 Tasks 플러그인에 없는 VaultTasks 확장입니다. Tasks 플러그인은 이 부분을 설명 글자로 보고, 날짜 필드는 그대로 읽습니다(그래서 날짜 필드들 **앞**에 씁니다).
- 반복 규칙은 `every [N] day|week|month|year` 와 끝의 `when done` 만 계산합니다. `every weekday`, `every week on Monday` 같은 규칙은 완료 표시만 하고 "다음 할 일은 직접 만들어 주세요" 라고 알려 줍니다.
- 기본 제외 폴더는 `Templates` 입니다. 점(`.`)으로 시작하는 폴더(`.obsidian`, `.trash` 등)와 8MB 넘는 파일은 읽지 않습니다.

## 파일을 고치는 방식

볼트는 사용자의 원본이라 아래를 지킵니다.

- 고치기 직전에 파일을 다시 읽어, 화면에 보이던 그 줄이 그대로 있을 때만 고칩니다. 줄이 옮겨졌으면 내용이 같은 줄이 딱 하나일 때만 그 줄을 고치고, 아니면 고치지 않고 "파일이 바뀌어 다시 읽었어요" 라고 알립니다.
- 고치는 줄 말고는 한 글자도 바꾸지 않습니다(CRLF/LF 줄바꿈, BOM, 마지막 줄바꿈 유무 그대로).
- 같은 폴더의 임시 파일(`.이름.vaulttasks-tmp`)에 다 쓴 뒤 이름을 바꿔, 도중에 꺼져도 반쯤 쓴 파일이 남지 않습니다.
- 파일 쓰기는 한 번에 하나씩 해서, 빠르게 여러 번 눌러도 한쪽 변경이 사라지지 않습니다.
- 삭제는 그 줄 하나만 지웁니다. 앱 안에 되돌리기는 없으니, 잘못 지웠으면 옵시디언의 파일 복구(File recovery) 기록이나 백업에서 되살려야 합니다.
- 새 할 일은 설정한 파일 끝에만 붙입니다. 파일이 없으면 만들고, 볼트 밖 경로(`../`)는 거부합니다.

## 알림

| 할 일 | 알림 시각 (기본값, 설정에서 바꿈) |
|---|---|
| 날짜만 있음 | 하루 전 09:00, 당일 09:00 |
| 시각 있음 (`⏰ 15:00`) | 30분 전, 정각 |
| 지남 | 하루 한 번 (끌 수 있음) |

- 앱이 꺼져 있던 사이 지나간 알림은 켤 때 12시간 안의 것만 한 번 보냅니다. 같은 알림은 두 번 보내지 않습니다(보낸 기록은 45일 지나면 지움).
- 한 번에 4개 이상이면 "할 일 N개" 로 묶어 한 번만 띄웁니다.
- 완료·취소한 할 일에는 알림을 보내지 않습니다.

## 설치

[Releases](../../releases) 에서 OS 에 맞는 파일을 받습니다.

| OS | 파일 |
|---|---|
| Windows | `VaultTasks_1.0.0_x64-setup.exe` (NSIS) 또는 `.msi` |
| macOS | `VaultTasks_1.0.0_aarch64.dmg` (Apple Silicon) / `_x64.dmg` (Intel) |
| Linux | `.deb` (Ubuntu·Debian, 패키지 이름 `vault-tasks`), `.rpm` (Fedora), `.AppImage` |

- 처음 켜면 옵시디언 설정(`obsidian.json`)에서 볼트를 찾아 보여 줍니다. **사용** 을 누르거나 폴더를 직접 고르세요. 볼트는 여러 개 넣을 수 있습니다.
- 서명하지 않은 빌드라 macOS 는 처음 열 때 "확인되지 않은 개발자" 경고가 납니다(Finder 에서 우클릭 > 열기). Windows 는 SmartScreen 경고에서 **추가 정보 > 실행**.
- Linux 에서 창 뒤가 비쳐 보이려면 컴포지터(GNOME·KDE 기본 켜짐)가 필요합니다. 트레이 아이콘은 `libayatana-appindicator3` 를 씁니다(deb·rpm 이 함께 설치). GNOME 은 AppIndicator 확장이 있어야 트레이 아이콘이 보입니다.

설정 파일: Windows `%APPDATA%\dev.vaulttasks.desktop\settings.json`, macOS `~/Library/Application Support/dev.vaulttasks.desktop/settings.json`, Linux `~/.config/dev.vaulttasks.desktop/settings.json`.

## 단축키

| 키 | 동작 |
|---|---|
| `Ctrl+N` (macOS `⌘N`) | 할 일 추가 |
| `Ctrl+F` | 검색 |
| `Ctrl+R` | 볼트 다시 읽기 |
| `Esc` | 설정 닫기 → 알림 띠 닫기 → 창 숨기기 |
| 머리줄 끌기 / 두 번 누르기 | 창 옮기기 / 접기·펼치기 |

트레이 아이콘: 왼쪽 클릭으로 보이기·숨기기, 메뉴에 할 일 추가·다시 읽기·항상 위·설정·종료.

## 직접 빌드

필요한 것: Rust 1.88 이상, Node 22, pnpm 10. Linux 는 추가로:

```bash
sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev
```

```bash
pnpm install
pnpm tauri dev          # 개발 실행
pnpm tauri build        # 설치 파일 → target/release/bundle/
cargo test --workspace  # 엔진 테스트
```

`.github/workflows/release.yml` 은 GitHub Release 를 공개하면 Windows(x64)·macOS(Apple Silicon, Intel) 설치 파일을 빌드해 붙입니다. `ci.yml` 은 푸시마다 세 OS 에서 엔진 테스트와 타입 검사를 돌립니다.

### CLI

```bash
pnpm cli list ~/Obsidian/MyVault            # 할 일 목록
pnpm cli list ~/Obsidian/MyVault --json     # JSON
pnpm cli alerts ~/Obsidian/MyVault --now "2026-12-17 09:00"   # 그 시각에 보낼 알림
```

CLI 는 앱 설정을 읽지 않으므로 제외할 폴더(예: Templates)도 함께 읽습니다.

## 구조

```
crates/vaulttasks-core   읽기(parse, scan) · 쓰기(edit) · 반복(recur) · 알림 계산(remind) · 볼트 찾기(obsidian)
src-tauri              창·트레이·파일 감시·알림·설정 저장 (Tauri 2)
src                    화면 (React 19, TypeScript, Tailwind 4, zustand)
scripts/gen-licenses.mjs  빌드 전에 오픈소스 고지 목록을 만듦 (설정 > 정보 > 오픈소스 라이선스)
```

## 알려진 한계

- **항상 아래(바탕화면에)** 는 OS·창 관리자마다 다르게 동작합니다. 창 관리자가 이 요청을 무시하면 보통 창처럼 보입니다. 특히 Linux Wayland 에서는 적용되지 않을 수 있습니다. 이 기능과 항상 위는 아직 실제 Windows·macOS·Linux 데스크탑에서 확인하지 못했습니다.
- 투명 창은 macOS 에서 비공개 API(`macOSPrivateApi`)를 써서, Mac App Store 에는 올릴 수 없습니다.
- Wayland 에서는 창 위치를 앱이 정할 수 없어 위치 기억이 적용되지 않을 수 있습니다.
- 옵시디언 앱을 거치지 않고 파일을 직접 읽고 쓰므로, 옵시디언이 그 파일을 열어 편집 중이면 옵시디언이 바뀐 내용을 다시 읽습니다(일반적인 외부 편집과 같음).
- Dataview 쿼리 결과, Tasks 플러그인의 쿼리 블록은 해석하지 않습니다(원본 체크박스만 읽음).

## 라이선스

MIT © 2026 Joon. 함께 들어간 오픈소스 목록과 라이선스 전문은 앱의 설정 > 정보 > 오픈소스 라이선스에 있습니다.
