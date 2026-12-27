# epsp-peer-rs

P2P地震情報 (EPSP) ピアクライアントの Rust 移植。公式 C# 実装
[p2pquake/epsp-peer-cs](https://github.com/p2pquake/epsp-peer-cs) (MIT) を参照し、
ピア参加・イベント受信・中継・地震感知情報の送信と、Linux ネイティブ GUI
(egui/eframe) を実装したものです。

> **⚠️ 実験的なリポジトリです。無保証です。**
>
> 本リポジトリは実験・検証目的のものであり、動作・正確性・安全性の
> いずれについても**一切保証しません**。地震情報の取得や防災判断の
> 根拠として使わないでください。公式クライアントの代替としても
> 保証されません。利用は自己責任でお願いします。
>
> 本リポジトリのコードは、AI アシスタント **Muse**（Meta）を使用して
> 作成しました。生成・変更されたコードには誤りが含まれる可能性が
> あります。
>
> 作者は割と無知で、かつ無責任です。質問に答えられるか怪しいので、
> 期待しないでください。気楽にやっているだけなので、サポートや
> 修正の約束はできません。

## Phase 1 (実装済み)

- サーバ参加シーケンス: プロトコル版通知 (131/212)、一時ピアID (113/233)、
  ポート開放チェック (114/234)、ピアデータ取得・接続 (115/235/155)、
  ピアID本割当 (116/236)、鍵割当 (117/237)、地域ピア数 (127/247)、
  プロトコル時刻同期 (118/238)、終了 (119/239)
- 維持シーケンス: エコー (123/243)、鍵再割当 (124/244)、ピア補充、時刻同期
- 終了シーケンス: 参加終了 (128/248)
- ピア待ち受け (既定6911) とピア間プロトコル全コード
  (551地震 / 552津波 / 555地震感知 / 556掲示板 / 561地域ピア・EEW /
  611-635 エコー・調査 / 612-634 バージョン・ID交換 / 694・698)
- 重複除去 (容量10000)、ホップ制限、地震感知情報の300秒重複除去
- PKCS署名/検証 (RSA PKCS#1 v1.5 + SHA1、MD5、Shift_JIS)
- CLIデーモン: 受信イベントをログ出力

地震感知情報の送信も実装済み (実ネットワークでの送信は未検証)。

## 使い方

```
epsp-peer-rs --area-code 350 --port 6911 --max-connections 4
```

環境変数: `EPSP_AREA_CODE`, `EPSP_PORT`, `EPSP_MAX_CONNECTIONS`, `EPSP_SERVERS`

## Phase 2 (実装済み): GUI

egui/eframe による Linux ネイティブ GUI。別バイナリ `epsp-peer-gui`
(feature `gui`)。Phase 1 コアを別スレッドで動かし、イベントを
チャネルで受け取る。

```
cargo build --release --features gui
./target/release/epsp-peer-gui          # 通常起動 (テーマはOS追従)
./target/release/epsp-peer-gui --demo   # 表示確認用の合成地震イベント入り
./target/release/epsp-peer-gui --theme light   # ライト固定 (dark/autoも可)
```

- テーマ: 本家同様OSのアプリテーマ追従が既定 (設定画面に項目は無い)。
  `--theme light|dark|auto`、環境変数 `EPSP_THEME`、設定 `theme=` で切替可
- 画面: 接続状態 (ピアID・接続数・ポート開放・鍵有無)、地域ピア合計、
  地震・津波・EEW・地震感知情報のイベント一覧と詳細
- 地図: 公式 Map 同梱の日本地図画像 (地理院タイル CC BY 4.0互換 /
  GSHHG・GMT LGPL v3、出典は assets/LICENSES.md) に震源 (赤×)、
  観測点震度 (色付き円)、地域ピア分布を重ね描画
- 地震感知情報の送信ボタンは鍵が無い場合無効表示
- デスクトップ通知 (notify-rust)。通知条件は最大震度の下限・EEW・津波・
  地震感知情報の有無。効果音は本家同梱 mp3 を埋め込み、EEW読み上げ
  (VOICEVOX:四国めたん) も本家音声を連結再生する。再生は
  ffplay / mpg123 / mpv / paplay のいずれか (mp3対応)。無い場合は
  `apt install ffmpeg` 等で導入。設定の Rust版追加項目で、地震情報は
  震度1〜7（5弱・5強・6弱・6強を含む）と海外ごとにカスタム音声
  ファイルを指定でき、チェックボックスでカテゴリごとに音を無効化できる
  (空欄は本家同梱音。感知・津波・EEWもファイル指定可)
- 設定: `~/.config/epsp-peer-rs/config.txt` (key=value)。地域コード・
  ポート・最大接続数・通知条件・通知音ファイル。GUIの設定画面から保存可
- 日本語フォントは同梱せず、システムフォント (Noto Sans CJK 等) を
  自動検出して使う。無い場合は `fonts-noto-cjk` の導入が必要
  (Debian: `apt install fonts-noto-cjk`)

## オリジナルとの差分

GUI はオリジナル WpfClient の構成 (情報/地震感知情報/履歴/設定/状態タブ、
種別別通知設定、感知情報集計、履歴保存・復元、地図ズーム/パン) に寄せてある。
実装済み/未実装/実装不可の差分表は [PARITY.md](PARITY.md) を参照。

## Debianパッケージ

Debian 13 (amd64) 向け `.deb` を作成できる。

```bash
./packaging/build-deb.sh
sudo apt install ./dist/epsp-peer-rs_0.2.0-1_amd64.deb
epsp-peer-gui
```

パッケージには GUI (`epsp-peer-gui`)、CLI (`epsp-peer-rs`)、
デスクトップエントリとアイコンが含まれる。起動時履歴取得には `curl`、
効果音・読み上げには `ffmpeg` 等、日本語表示には Noto Sans CJK 等の
フォントを推奨する。
