# Gamma Keeper

[English README (README.md)](README.md)

**Gamma Keeper**는 Windows 환경에서 모니터별 256단계 RGB 감마 LUT(Look-Up Table)를 백업하고 선택적으로 복원할 수 있는 Rust 기반의 경량 독립형 데스크톱 유틸리티입니다.

GPU 드라이버 클린 재설치, Windows 업데이트, 또는 모니터 연결 구성 변경 등으로 Windows 디스플레이 색 교정(`dccw.exe`)이나 사용자 감마 보정값이 초기화되었을 때 저장해 둔 감마 곡선을 즉시 되살릴 수 있도록 설계되었습니다.

---

## 주요 기능

- **모니터별 감마 백업 및 복원 (`GetDeviceGammaRamp` / `SetDeviceGammaRamp`)**
  - 활성화된 각 디스플레이의 256단계 16비트 RGB 채널별(`R` / `G` / `B`) Windows GDI 감마 LUT를 읽고 적용합니다.
  - `SetDeviceGammaRamp` 호출 직후 **다시 읽기(Read-back) 검증**을 수행하여, OS·HDR·야간 모드·드라이버가 변경을 조용히 무시하는 경우를 정확히 감지해 오류로 안내합니다.
  - 모니터별로 한 번에 선형 기본값(`GammaRamp::identity()`, 감마 1.0)으로 되돌리는 **기본값(1.0) 복원** 기능을 제공합니다.
- **다계층 EDID·GPU 포트 기반 하드웨어 매칭 (`QueryDisplayConfig` + 레지스트리 EDID)**
  - Win32 `QueryDisplayConfig`(`QDC_ONLY_ACTIVE_PATHS`), `DisplayConfigGetDeviceInfo`, `EnumDisplayMonitors`, `EnumDisplayDevicesW`(`EDD_GET_DEVICE_INTERFACE_NAME`) 및 `Win32_System_Registry`(`HKLM\SYSTEM\CurrentControlSet\Enum\DISPLAY\<PnP>\<Inst>\Device Parameters\EDID`)를 통해 모니터 고유 하드웨어 식별 정보, GPU 연결 포트(`DisplayPort #0`, `HDMI #0` 등), PnP 하드웨어 ID(`pnp_id`), EDID 모델명, 장치 인터페이스 경로(`\\?\DISPLAY#...`), GDI 슬롯(`\\.\DISPLAY1`), 데스크톱 좌표(`desktop_origin`), 해상도, 주 모니터 여부, HDR 활성화 상태를 조회합니다.
  - 원본 VESA EDID 바이트를 파싱(`parse_edid_identity`)하여 불변의 **EDID 시리얼**을 추출하고(`0xFF` ASCII 시리얼 디스크립터를 숫자 시리얼 `edid[12..16]`보다 우선하며 `0x00000000`, `0x01010101`, `0xFFFFFFFF` 같은 더미 값 제외), 원본 EDID 바이트에 대한 64자 SHA-256 **EDID 지문 해시**(`edid_hash`)를 계산합니다.
  - Nvidia/GPU 드라이버 재설치로 `monitor_device_path` 인스턴스 UID가 재발급되거나 디스플레이 번호(`\\.\DISPLAY*`)가 바뀌더라도 상위 우선순위가 하위 규칙에 밀리지 않도록 **6단계 고유 할당 알고리즘**으로 자동 매칭합니다:
    1. **EDID 시리얼 일치** (`edid_serial` + `pnp_id` — 동일 모델 모니터 2대 이상도 드라이버 재설치나 포트 교체 후 정확히 구분)
    2. **하드웨어 ID 일치** (`monitor_device_path`, 대소문자 무시)
    3. **EDID 지문 일치** (남은 후보 중 1:1로 유일한 SHA-256 `edid_hash`에 한해 매칭, 동일 EDID 중복 시 오매칭 방지)
    4. **GPU 포트 일치** (동일 `pnp_id`/모델명 + 유일한 `(output_technology, connector_instance)` — 시리얼이 없거나 더미인 동일 모델 모니터를 GPU 포트로 구분)
    5. **모델명 일치** (EDID `friendly_name`, 동일 모델 경합 시 `desktop_origin`, 해상도, 주 모니터 여부로 우선 순위 결정)
    6. **디스플레이 슬롯 일치** (`gdi_device_name`, 예: `\\.\DISPLAY1`)
  - 모니터 카드와 복원 드롭다운에 EDID 시리얼(`SN: ...`) 및 GPU 포트 배지를 직접 표시하고(호버 툴팁에 PnP ID, EDID 지문, 전체 장치 경로 제공), 필요 시 수동 선택도 가능합니다.
- **휴대용 JSON 프로필 및 모니터별 선택 적용**
  - 읽기 가능한 모든 모니터의 감마 데이터를 메타데이터(생성 시각, 선택 메모)와 함께 하나의 JSON 파일(`format_version: 1`)로 저장합니다.
  - 체크박스를 통한 일괄 적용 또는 카드별 개별 적용을 지원하며, 다른 모니터의 보정 프로필을 교차 선택해 적용하는 것도 가능합니다.
- **Windows 기본 ICC (`vcgt`) 기반 재부팅·잠금 해제 영구 유지 (시작 프로그램 없음)**
  - 감마 프로필을 적용(개별·일괄)하면 `SetDeviceGammaRamp`로 화면에 즉시 적용(Read-back 검증 포함)함과 동시에, 256×3 16비트 `vcgt` 테이블을 담은 표준 빅엔디안 ICC v2.4 모니터 프로필(`src/icc.rs`, `GammaKeeper_<id>_<hash8>.icc`, `MS00` 태그 제외)을 생성합니다.
  - 관리자 권한(UAC), 상주 백그라운드 프로세스, `HKCU\...\Run` 시작 프로그램 등록 없이—따라서 **로그인 지연 없이**—사용자별 WCS 관리(`WcsSetUsePerUserProfiles(..., true)`)를 켜고, 프로필을 설치(`InstallColorProfileW`)·연결(`WcsAssociateColorProfileWithDevice`)한 뒤 `CURRENT_USER` 기본 프로필로 지정(`WcsSetDefaultColorProfile`)하며 이전 `GammaKeeper_*.icc` / `CalibratedDisplayProfile*` 연결을 정리합니다.
  - **기본값(1.0) 복원**을 누르면 GDI LUT를 선형 `1.0`으로 되돌리고 사용자별 WCS 기본 프로필을 `sRGB Color Space Profile.icm`으로 전환(`reset_and_persist_monitor_gamma_in`)해 재부팅 후에도 선형 `1.0` 상태가 유지됩니다.
  - PC의 Windows 색 교정 관리(`WcsGetCalibrationManagementState`)가 꺼져 있으면 상단에 닫을 수 있는 경고 배너를 띄워 원클릭 버튼(필요 시 `--enable-wcs-calibration` UAC `runas` 호출)으로 켤 수 있습니다.
  - 이전 버전에서 남은 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\GammaKeeper` 항목은 일반 실행 시 또는 구 `--apply-startup` 인자 호출 시 조용히 자동 삭제됩니다(창을 띄우지 않고 즉시 종료).
- **Windows 디스플레이 색 교정(`CalibratedDisplayProfile-*`) 충돌 감지 및 원클릭 해제**
  - 모니터 장치 ID(`MONITOR\...`)를 기준으로 Windows 색상 시스템(`WcsGetCalibrationManagementState`, `WcsGetUsePerUserProfiles`, `WcsGetDefaultColorProfile`)을 조회해 활성 ICC 프로필이 Gamma Keeper 영구 프로필(`GammaKeeper_*.icc`, **영구 ICC 프로필 적용됨** 배지 및 파일명 툴팁 표시)인지 `dccw.exe` / `Calibration Loader`가 생성한 `CalibratedDisplayProfile-*.icc`인지 구분합니다.
  - Gamma Keeper가 아닌 외부 교정 프로필(`CalibratedDisplayProfile-*`)이 활성화되어 있으면 해당 모니터 카드에 **Windows 색 교정 활성** 경고 배지, 상단 충돌 안내 배너, **Windows 교정 해제** 버튼을 표시합니다.
  - **Windows 교정 해제**를 누르면 관리자 UAC 없이 `CURRENT_USER` 범위에서 `WcsSetUsePerUserProfiles`를 켜고 `CalibratedDisplayProfile*` 연결을 해제한 뒤 기본 `sRGB Color Space Profile.icm`을 사용자별 기본 프로필로 지정하면서 현재 LUT를 유지합니다.
- **실시간 RGB 감마 곡선 시각화**
  - 256단계 R/G/B LUT 곡선과 1.0 선형 기준선을 그래프로 표시하며, 중간톤(`i = 32..=224`) 기준 채널별 감마 추정치(`R γ / G γ / B γ`)와 선형 대비 편차를 계산해 보여줍니다.
  - 프로필 적용 시 현재 모니터 감마(점선) 위에 적용할 프로필 감마(실선)를 겹쳐 미리 확인할 수 있습니다.
- **Fluent 2 UI 및 Windows 언어 자동 감지 (한국어 / English)**
  - Windows `Segoe UI` 및 `맑은 고딕(malgun.ttf)` 폰트를 활용한 Fluent 2 라이트/다크 모드를 지원합니다.
  - 첫 실행 시 Windows 기본 UI 언어(`GetUserDefaultUILanguage`)를 자동 감지하며, 상단 언어 전환 UI로 한국어/영어를 즉시 전환하고 설정을 유지합니다.

---

## 기술 스택

- **언어:** Rust (Edition 2024)
- **GUI:** `eframe` / `egui` `0.37.0` (`wgpu` 백엔드)
- **Win32 API:** `windows` `0.62.2` (`Win32_Foundation`, `Win32_Graphics_Gdi`, `Win32_Devices_Display`, `Win32_System_Registry`, `Win32_UI_ColorSystem`, `Win32_Globalization`)
- **파일 대화상자 및 경로:** `rfd` `0.18.0`, `directories` `6.0.0`
- **직렬화 및 시간:** `serde`, `serde_json`, `chrono`

---

## 빌드 및 실행 방법

### 사전 요구 사항

- **운영체제:** Windows 10 또는 Windows 11
- **도구 체인:** Rust & Cargo (Edition 2024 지원 버전; Rust 1.100.0에서 검증)

### 빌드 명령어

```powershell
git clone https://github.com/KaitouJoker/gamma-keeper.git
cd gamma-keeper

# 단위 테스트 실행 (비파괴적 모니터 열거 스모크 테스트 포함)
cargo test

# 릴리스 바이너리 빌드
cargo build --release
```

빌드가 완료되면 다음 경로에 단일 실행 파일이 생성됩니다:

```text
target\release\gamma-keeper.exe
```

생성된 실행 파일을 직접 실행하거나 아래 명령으로 바로 실행할 수 있습니다:

```powershell
cargo run --release
```

---

## 사용 방법

1. **보정 및 백업:** Windows 디스플레이 색 교정(`dccw.exe`) 등으로 모니터를 보정한 뒤 Gamma Keeper를 실행합니다. 필요하면 메모(예: *"Nvidia 드라이버 재설치 전 보정값"*)를 입력하고 상단의 **현재 보정값 저장...**을 클릭해 `.json` 파일로 백업합니다.
   - 기본 저장 폴더: `%USERPROFILE%\Documents\GammaKeeper\`
   - 기본 파일명 형식: `gamma-profile-YYYYMMDD-HHMMSS.json`
2. **프로필 불러오기:** 드라이버 재설치나 모니터 구성 변경 후 **프로필 불러오기...**로 저장한 `.json` 파일을 엽니다. EDID 시리얼, 하드웨어 ID, EDID 지문, GPU 포트, 모델명, 디스플레이 슬롯의 6단계 우선순위로 자동 매칭됩니다.
3. **미리보기 및 영구 적용:** 겹쳐 그려진 RGB 감마 곡선과 매칭 배지를 확인한 뒤, 드롭다운/체크박스를 조정하고 **이 모니터만 적용** 또는 **선택한 모니터에 감마 적용**을 클릭합니다. 화면 즉시 적용과 동시에 사용자별 `GammaKeeper_*.icc` (`vcgt`) 프로필이 Windows 색상 관리에 등록되어 시작 프로그램 없이도 재부팅·잠금 해제 후 자동 유지됩니다.
4. **기본값 복원 및 기존 교정 정리:** 선형 `1.0`으로 되돌리려면 모니터 카드의 **기본값(1.0) 복원**을 클릭해 `sRGB Color Space Profile.icm`으로 전환하세요. 모니터 카드에 **Windows 색 교정 활성** 배지가 보이면 **Windows 교정 해제** 버튼으로 기존 `CalibratedDisplayProfile-*` 덮어쓰기를 UAC 없이 해제할 수 있습니다. 상단에 Windows 색 교정 관리가 꺼져 있다는 배너가 보이면 **Windows 색 교정 관리 켜기 (관리자)**를 한 번 눌러 활성화하세요.

---

## 프로필 JSON 형식 및 앱 설정 경로

저장되는 프로필 JSON은 `format_version: 1` 스키마를 따릅니다 (`v1.2.0`에 추가된 EDID·GPU 포트 식별 필드는 `#[serde(default)]` 선택 필드로 처리되어 `v1.0.0` / `v1.1.0`에서 저장한 기존 JSON 파일과 100% 하위 호환됩니다):

```json
{
  "format_version": 1,
  "created_at": "2026-11-30T18:15:00+09:00",
  "note": "Nvidia 드라이버 재설치 전 보정값",
  "monitors": [
    {
      "friendly_name": "AORUS FI27Q-X",
      "monitor_device_path": "\\\\?\\DISPLAY#GBT270E#...",
      "gdi_device_name": "\\\\.\\DISPLAY1",
      "pnp_id": "GBT270E",
      "edid_serial": "20490B002169",
      "edid_hash": "a3f1c8...64자-sha256-hex...",
      "connector_label": "DisplayPort #0",
      "output_technology": 10,
      "connector_instance": 0,
      "desktop_origin": [0, 0],
      "resolution": [2560, 1440],
      "is_primary": true,
      "ramp": {
        "red": [0, 257, "... 256개 u16 항목 ..."],
        "green": [0, 257, "... 256개 u16 항목 ..."],
        "blue": [0, 257, "... 256개 u16 항목 ..."]
      }
    }
  ]
}
```

사용자 설정(선택한 언어 및 라이트/다크 테마 모드)은 아래 경로에 저장됩니다:

```text
%APPDATA%\gamma-keeper\config\settings.json
```

모니터별 영구 `vcgt` ICC 프로필(`GammaKeeper_*.icc`)은 Windows 색상 디렉터리(`%SystemRoot%\System32\spool\drivers\color\`)에 설치되어 Windows 색상 시스템(`CURRENT_USER` 범위)에 연결됩니다.

---

## Windows 환경 제약 및 주의 사항

- **HDR 모드 (`advancedColorEnabled`):** 모니터에 Windows HDR이 켜져 있으면 Windows 및 그래픽 드라이버가 GDI `GetDeviceGammaRamp` / `SetDeviceGammaRamp` 호출을 차단하거나 무시할 수 있습니다. Gamma Keeper는 `DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO`로 HDR 상태를 감지해 **HDR 켜짐** 경고 배지를 표시합니다. GDI 감마를 백업하거나 복원하려면 먼저 HDR을 꺼 주세요.
- **휘발성 GDI LUT와 네이티브 ICC `vcgt` 영구 유지:** 단순 `SetDeviceGammaRamp` 호출만으로는 재부팅·절전/복귀·UAC 전환·잠금 해제 시 감마가 초기화되며, 기존 `dccw.exe` 프로필(`CalibratedDisplayProfile-*.icc`)이 있으면 Windows `Calibration Loader`가 이전 보정값으로 덮어씁니다. Gamma Keeper는 사용자별 WCS에 네이티브 `GammaKeeper_*.icc` (`vcgt`) 프로필을 설치·활성화하므로 시작 프로그램 없이도 Windows 자체 기능이 재부팅과 잠금 해제 시 감마를 유지합니다. (단, 단독 전체 화면 게임이나 Windows 야간 모드가 켜진 동안에는 일시적으로 덮어씌워질 수 있으며, PC의 Windows 색 교정 관리가 켜져 있어야 로그인 시 `vcgt`가 로드됩니다.)
- **OS 안전 제한:** Windows는 평탄하거나 비단조(non-monotonic)이거나 극단적으로 어두운/밝은 감마 곡선을 `SetDeviceGammaRamp`에서 거부합니다. Gamma Keeper는 적용 직후 Read-back 검증을 통해 조용한 거부를 감지하고 사용자에게 알립니다.

---

## 프로젝트 구조

```text
├── Cargo.toml
├── Cargo.lock
├── LICENSE
├── LICENSE.txt
├── README.md
├── README_KR.md
├── Release/
│   ├── Release v1.0.0.md
│   ├── Release v1.1.0.md
│   ├── Release v1.2.0.md
│   └── Release v1.3.0.md
├── assets/
│   ├── gamma-keeper.ico  # 다중 해상도 Fluent 2 Windows 애플리케이션 아이콘
│   └── icon_64.rgba      # eframe 창 및 작업 표시줄용 64x64 RGBA8888 아이콘
├── build.rs              # Windows 실행 파일(.exe)에 PE 아이콘 리소스 임베딩
└── src/
    ├── main.rs         # Windows GUI 진입점, --enable-wcs-calibration 및 레지스트리 정리
    ├── lib.rs          # 라이브러리 모듈 내보내기
    ├── app.rs          # 좌/우 2단 Fluent 2 UI, 영구 ICC 상태 배지 및 WCS 안내 배너
    ├── ui_widgets.rs   # 카드, 배지, 액션 배너 및 256단계 RGB 감마 곡선 그래프
    ├── theme.rs        # Fluent 2 라이트/다크 색상 및 Windows 폰트 로드
    ├── settings.rs     # Windows UI 언어 감지 및 settings.json 저장/로드
    ├── icc.rs          # 빅엔디안 ICC v2.4 모니터 프로필 및 vcgt 256x3 LUT 생성기
    ├── i18n.rs         # 한국어 / 영어 다국어 문자열 테이블
    ├── types.rs        # GammaRamp, LiveMonitor, SavedMonitor, GammaProfile 및 EDID 파싱
    ├── win32_gamma.rs  # DisplayConfig/GDI/레지스트리 EDID, WCS ICC 영구 적용 및 감마 제어
    └── profile_io.rs   # JSON 프로필 검증, 파일 I/O 및 6단계 모니터 자동 매칭
```

---

## 라이선스

이 프로젝트는 [GNU General Public License v3.0](LICENSE.txt) 라이선스를 따릅니다.
