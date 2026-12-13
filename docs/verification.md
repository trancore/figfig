# 検証

## figfig v0.0.2

- Apple Silicon と Intel の CI で自動テスト、本番ビルド、アプリの署名検査が成功しました。初回のアクセシビリティ許可を待ってヘルパーを再起動する処理は、CLI の統合テストで確認しました。[リリース対象コミットの CI](https://github.com/trancore/figfig/actions/runs/46430652320)
- 公開アーカイブがタグのコミットから生成され、Draft と同じ SHA-256 を持つことを確認しました。公開した Formula は tap の `main` に反映されました。[v0.0.2 の成果物](https://github.com/trancore/figfig/releases/tag/v0.0.2)・[公開 Formula](https://github.com/trancore/homebrew-tap/blob/996d90eaf5b5a069a16d5fd384a2ead2787785fa/Formula/figfig.rb)
- 公開 tap の Apple Silicon・Intel CI で `brew style`、`brew audit --strict`、ソースからのインストール、`brew test`、アンインストールが成功しました。[Homebrew tap の CI](https://github.com/trancore/homebrew-tap/actions/runs/46432432586)
- 初回のアクセシビリティ許可を設定する実機操作、Terminal.app／iTerm2 での候補表示・挿入、v0.0.1 からの `brew upgrade` は未確認です。

## figfig v0.0.1

- Apple Silicon で Rust の Clippy とテスト、UI テスト3件、zsh・CLI・JetBrains を含む統合テスト34件、パッケージ済みヘルパーの起動・通信・停止など7項目を確認しました。[準備 PR](https://github.com/trancore/figfig/pull/8)
- Intel の CI で自動テスト、本番ビルド、アプリの署名検査が成功しました。[Intel CI](https://github.com/trancore/figfig/actions/runs/44354192027/job/134977731504)
- Draft のソースと SHA-256 を検証し、検証専用 tap で監査・ビルド・`brew test`・削除に使ったソースと一致することを確認しました。[v0.0.1 の成果物](https://github.com/trancore/figfig/releases/tag/v0.0.1)
- Apple Silicon で公開 tap から `brew install trancore/tap/figfig`、`brew test`、`figfig --version`、`brew uninstall` が成功しました。[公開 Formula](https://github.com/trancore/homebrew-tap/blob/main/Formula/figfig.rb)
- Terminal.app／iTerm2 での候補表示・挿入などの実画面操作と、次の公開版へのアップグレードは検証が残っています。

## 2026-11-18の内蔵ターミナル連携

- Apple Silicon・macOS 27.0.1でRust 27件、CLI・シェル・ネイティブ・JetBrains統合27件、UI 3件が成功。Clippy（警告をエラー扱い）、TypeScript検査、日英ドキュメントの型検査・ビルドが成功。
- 最終の本番ビルドとad-hoc署名検査が成功。実際のパッケージ済み描画ヘルパーで自動起動、設定通知、一時停止／再開、doctor、不正な登録パスの拒否、補完応答、正常終了の7項目を確認し、通常のヘルパー起動へ戻した。実際の `.zshrc` は変更していない。
- VSCode・Cursor・Zed・主要JetBrains IDEの共通ホスト定義を追加。VSCode／CursorのPTYホスト、JetBrainsのpty4jヘルパーを経由しても実際のホストPIDを特定することを、実プロセスとRustブリッジで検証。
- 共通の `figfig setup terminal` と従来の `setup zed` が同じカーソル取得ヘルパーを導入・削除し、再実行で重複しないことを一時HOMEで検証。
- VSCode／Cursorはxterm入力欄のDOMクラスを確認してAccessibility座標を優先し、InputMethodKitを補助として使う。ZedはInputMethodKitを継続。旧座標フレームとの互換、座標原点の違い、期限切れ・異なるPID／要求IDの応答拒否を検証。
- IntelliJ IDEA 2025.3.2のSDK・付属JDK 21でJetBrainsプラグインZIPをビルド。実Javaアダプターと一時Unixソケットで、JediTermの高さ0の正規化、ペイン識別、IME変換状態、検索欄の除外、不正フレーム・PID不一致・公開ソケットの拒否、接続終了後のソケット削除を検証。UI座標はテスト用fixtureであり、実IDEの表示確認ではない。
- VSCodeの実画面では内蔵ターミナルの入力欄を確認したが、自動入力で表示状態の変化を確認できず、実際のポップアップ表示・挿入の受け入れ確認は未完了。更新後の共通入力メソッドはmacOSによる有効化が必要で、今回のセットアップはOS側で拒否された。ログアウト・ログイン後の `figfig setup terminal` 再実行とエディタ再起動が必要。
- VSCode／Cursor／Zedの実表示、JetBrains Classic／Reworkedの実機確認、製品ごとの互換性、日本語IME、分割ペイン、ズーム、複数画面は未確認。識別対応・自動テスト成功を実機の動作確認済みとは扱わない。

### Zedで表示されない場合の再調査

Zed 1.28.1で、シェル連携・描画ヘルパー・アクセシビリティ・候補設定は正常だが、パレット入力メソッドは登録済み・無効・未選択と確認。`TISEnableInputSource`は0を返しても無効のままで、ユーザーの明示的な許可を得て実行した `TISSelectInputSource` は-50を返した。初回登録後のmacOSへのログインし直しは未実施だった。

再ログイン後もパレットは無効だったため、Zedでカーソル位置を取得できない場合は、アクセシビリティで前面ウィンドウの位置を取得し、同じグラフィカルなポップアップを下部に配置する。ヘルパーは起動時にZedのフォーカスを維持する。Zed 1.28.1を前面にした状態で本番ヘルパーと検証用zshを接続し、`git f` でWindowServerに320×42ポイントの補完ウィンドウが表示されることを確認した。Tabで `git fetch ` が挿入され、候補ウィンドウは閉じた。

下部ターミナルの配置修正では、実環境と同じ1,458×342ポイントの表示領域を持つ検証用zshを使用した。Zedを前面にした状態で3行目と9行目のカーソル応答を模擬し、それぞれ入力行の下に補完ウィンドウが移動することを確認した。Tabで候補が挿入され、ウィンドウは閉じた。

## 2026-11-18のHomebrew公開準備の確認結果

- Apple Silicon・macOS 27.0.1で、コミット `d4e29633a41f5b22564b0c12b8e682665315116e` のソースアーカイブを検証専用tapからHomebrewでビルド・インストール。公開用tapにはローカル検証用Formulaを配置していない。
- 最終Formulaで `brew style`、`brew audit --strict`、`brew test` が成功。CLIのバージョン・補完・zsh初期化、`libexec/figfig.app` の配置、ad-hoc署名を確認。
- 検証用パッケージの `brew uninstall` と検証用tapの削除が成功。実際の `.zshrc` とmacOSの権限は変更していない。
- CLI 5件、zsh 6件、Formula生成3件、リリース生成5件の計19件が成功。リリース生成は一時Gitリポジトリを使い、タグ・コミット・バージョンの不一致拒否、アーカイブとSHA-256・Formulaの整合、再生成時の同一性、未コミットファイルの除外を確認。
- PTY／Unixソケットを使う既存テストはサンドボックス内では許可不足となるため、使い捨てのHOMEとテスト用プロセスを使って制約外で実行。
- リリース用・tap用ワークフローのactionlint、日英ドキュメントの型検査・サイトビルドが成功。
- Intelでの今回のFormulaのビルド、GitHub上でのDraft Release作成、公開URLからの正式tap導入、バージョン間のアップグレード、実ターミナルでの今回のネイティブ操作は未確認。公開後のCI・受け入れ確認に残す。

## 2026-11-17の補完UI確認結果

- 幅320px・行高20pxの1行リスト、候補種別ごとの7色の配色、選択行のマーカー、フッターの説明表示へ更新。
- `pnpm test`でUIテスト3件が成功。選択変更に伴う説明とARIAの関連付け、空の候補一覧、説明がないディレクトリの`folder`表示を確認。
- `pnpm exec tsc --noEmit`、`pnpm exec vite build`、`cargo check -p figfig-desktop --locked --offline`、`cargo fmt --all -- --check`が成功。
- Safariのプレビューで候補1・4・12件、選択変更、長い候補名・説明の省略表示、種類ごとの配色を確認。
- 更新後のTauri実ウィンドウの描画は未確認。ブラウザの確認結果を、実ターミナルでの位置・フォーカス・挿入操作の確認済みとは扱わない。

## 2026-11-16の確認結果

- Apple Silicon・macOS環境でTypeScriptの型検査、ポップアップUIテスト2件、Rustテスト20件、CLI統合テスト5件、zsh統合テスト6件、Formula生成テスト2件を実行。
- Rustワークスペース全体のClippy（警告をエラー扱い）と、本番`.app`生成・ad-hoc署名の検査を実行。
- リファクタリングでCLIの起動管理・シェル通信・初期設定、描画ヘルパーの接続処理・状態管理、動的候補生成を分割。NUL区切り入力、JSONフレーム上限、引数解釈、切断後の遅延応答を回帰テストで確認。
- CLIへの統一に伴い、設定ウィンドウ・メニューバーを削除。自動起動、設定の保存と通知、一時停止／再開、初期設定のバックアップと重複回避をテスト専用プロセスで確認。
- 本番ビルドした実際のヘルパーでも、CLIブリッジからの自動起動、設定の即時通知、一時停止／再開、診断、補完ワーカーからの候補応答、終了を`python3 scripts/smoke-cli.py`で確認。テスト終了時にヘルパーも停止。
- Terminal.appとiTerm2で`git ch`の基本表示はCLI化前の版でユーザーによる手動操作で確認済み。CLI化後も座標取得・挿入処理は同じ実装を使用するが、以下の詳細な実機操作は別途確認する。
- Intel上でのビルド、公開tapからの導入・更新・削除、および下記の詳細なIME・複数画面・フルスクリーンなどの操作は未確認。CIジョブと確認手順を用意している。

## 自動検証の担当範囲

| レベル | 対象 | 実依存／モック | コマンド |
| --- | --- | --- | --- |
| Unit | 入力解析、引用、状態更新、遅延応答、通信フレーム、CLIのNUL区切り入力 | ファイルなし、インメモリのストリーム | `cargo test -p figfig-core --lib`、`cargo test -p figfig-cli` |
| Component | 選択行とフッター説明の関連付け、空の候補一覧、説明なしのディレクトリ | React・jsdom | `pnpm test` |
| Integration | パス、Gitブランチ、package scripts | 一時ディレクトリと実Git | `cargo test -p figfig-core --test completions` |
| Integration | ZLE・Rustブリッジ・ソケット、Enter、Tab、上下、履歴、接続断 | 実zsh・PTY・Rust CLI、テスト用バックエンド | `pnpm run test:shell` |
| Integration | CLIの初期設定・検証・設定通知・一時停止・自動起動 | 一時HOME／ZDOTDIR、実CLI、独立したテスト用ヘルパー | `pnpm run test:shell` |
| Packaging | バージョン付きFormulaの構文・入力検証 | Python標準ライブラリとRuby | `pnpm run test:shell`に含む |

実ヘルパーのCLI検証は、`pnpm run build:release`の後、既存のfigfigヘルパーを終了した状態で`python3 scripts/smoke-cli.py`を実行する。独立した一時設定で起動し、実際のシェル設定やmacOSの権限は変更しない。ディスプレイのあるmacOS環境での検証用で、通常のCIテストとは分ける。

既存実装がない新規プロジェクトのため、上記を初期テスト基盤とする。静的なUI画像の差分テストは、実機レイアウトの基準が固まるまで導入しない。ネイティブの権限・フォーカス・座標はモックの成功を実機での成功と扱わない。

## macOSでの操作確認

`figfig setup`と`figfig permissions`を一度実行し、新しいシェルを開いて、Terminal.appとiTerm2の**両方**で以下を確認する。下記は確認手順であり、CIの合格だけで完了にしない。

- `git ch`で入力位置の近くに候補が出る。キー入力のフォーカスがターミナルに残る。
- 上下で選択し、Tab／Enterで挿入する。続きの候補が新しい入力位置に自動で表示され、候補が空のときやEscで閉じた後にEnterで実行できることを確認する。
- `cd src` と確定したときの候補名と入力を確認し、子を選ぶと `cd src/components` のようにパスが続くことを確認する。
- `git status --s`、`git switch fe`、`pnpm run te`で文脈に沿う候補になる。
- 日本語・空白・引用符を含むファイルを作り、挿入結果が単一の引数になる。
- 日本語IMEで変換・候補選択・確定し、変換操作を横取りしない。
- 複数行の入力、行の折り返し、カーソルを単語の途中へ移動した場合に置換範囲を確認する。
- 別アプリ・タブ・iTerm2の分割ペインへ移動すると候補が消える。移動先で入力すると新しい候補が出る。
- ウィンドウ移動、リサイズ、フルスクリーン、倍率の異なる複数画面、画面下端でポップアップの位置を確認する。
- 候補一覧が有効で候補が空のとき、Tabを押しても入力がそのままであることを確認する。ヘルパー停止、候補一覧の無効化、一時停止で元のTab操作に戻ることを確認する。
- 手動でアプリを起動せずに候補が出る。設定ウィンドウやメニューバーアイコンが表示されない。
- `figfig pause`／`resume`、`config set history false`、設定の保存と再起動後の読み込みを確認する。
- プロンプトの初期化後にfigfigを読み込み、補完が動作することを確認する。

## 完了条件

自動検証、本番ビルド、ad-hoc署名の検査に加え、上記の両ターミナルでの操作確認と、公開後のHomebrew導入・更新・削除を実施して初期公開版の受け入れを完了する。実機権限や公開先の不足により実施できない項目は、未確認としてリリース判断に残す。
