# 同梱データの入手元とライセンス

いずれも公式クライアント epsp-peer-cs (MIT, Copyright (c) 2018 P2PQuake
development team) の `Map/Resources/` から取得した。

- `japan-gsi_1024.png` / `japan-gsi_2048.png` / `japan-gsi_4096.png`: 日本地図画像 (本家 `Map/Resources/Maps/japan-gsi_*-8bit.png` そのまま。画面ごとに本家と同じ解像度を使い分ける)。描画範囲は左上 北緯47度・東経121度、
  右下 北緯23度・東経150度、メルカトル図法。日本部分は地理院タイル
  (国土地理院) を使用し CC BY 4.0 互換。それ以外の部分は GSHHG データを
  GMT で生成したもので LGPL v3
  (https://www.gnu.org/licenses/lgpl-3.0.html)。
  出典表示: 国土地理院 地理院タイル。
- `Areas.csv`: 震度観測区域名・代表座標。区域名は気象庁「緊急地震速報や
  震度情報で用いる区域の名称」に基づく (CC BY 4.0)。
- `Stations.csv`: 震度観測点名・座標。気象庁「震度観測点」に基づく
  (CC BY 4.0)。
- `UserquakeAreas.csv`: 地域コードと代表座標。気象庁公開情報 (CC BY 4.0)
  の加工データ。
- `icons/*.png`: 本家 WpfClient `Resources/Icons/` (userquake/tsunami/eruption
  の黒・白・赤・黄・灰) と `Resources/MapOverlays/` の凡例画像
  (quake_note / userquake_note / tsunami_note_*)
  および `Resources/Scales/` (震度アイコン scale_10〜scale_70)、
  本家 Map `Resources/Images/` (感知情報の信頼度ラベル
  confidence_A〜F.png)。いずれも
  epsp-peer-cs (MIT, Copyright (c) 2018 P2PQuake development team) から流用。
  MITライセンス本文はリポジトリルートの LICENSE を参照。
- `area_polygons.txt`: 本家 `Map/Resources/Points/earthquake.json` と
  `userquake.json` (気象庁公開情報、CC BY 4.0。userquake は加工データ) の
  区域ポリゴンを描画用テキストに変換したもの。
- `EEWPrefs2EarthquakeAreaCodes.csv` /
  `UserquakeAreas2EarthquakeAreaCodes.csv`: 本家 `Map/Resources/Points/`
  のコード対応表 (epsp-peer-cs、MIT)。
- EEW震源名・対象府県名テーブル: 本家 `Map/Model/EEWConverter.cs` (MIT) から移植。
- `tsunami_lines.txt`: 本家 `Map/Resources/Points/tsunami.json` (気象庁公開
  情報、CC BY 4.0) の沿岸線を `TsunamiAreaCodes.csv` の予報区名で引ける
  形に変換したもの。
- `sounds/*.mp3` / `sounds/EEW/*.mp3`: 本家 WpfClient
  `Resources/Sounds/` の効果音 (P2PQ_Snd0〜4/9/t、EEW_Beta) と EEW
  読み上げ音声 (地域コード名 mp3、eew/eew_cancelled/eew_followup/
  announce_areas/guidance)。epsp-peer-cs (MIT, Copyright (c) 2018
  P2PQuake development team) から流用。読み上げ音声は VOICEVOX
  四国めたん で生成された素材 (本家設定画面の表記・
  EEW_VOICEVOXproject.vvproj による)。VOICEVOX の利用規約上、
  クレジット表記「VOICEVOX:四国めたん」が必要なため、設定画面の
  音声読み上げ項目に明記している。
- `packaging/epsp-peer-rs.png`: アプリケーションアイコン。本家
  `AutoUpdater/Resources/icon.png` (epsp-peer-cs、MIT) から流用。
