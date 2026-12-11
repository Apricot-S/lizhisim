# 用語集

この文書は、設計文書、コード、schema、protocol で用いる識別子の規範である。日本語の説明文をピンインへ置き換えることが目的ではなく、英字識別子の表記揺れをなくすことが目的である。

## 参照する節

- [用語集](#用語集)
  - [参照する節](#参照する節)
  - [1. 識別子の原則](#1-識別子の原則)
  - [2. 確定済みの麻雀用語](#2-確定済みの麻雀用語)
    - [2.1 牌・行為・進行](#21-牌行為進行)
      - [`TileKind` variantとcompact notation](#tilekind-variantとcompact-notation)
  - [3. 確定済みの英語用語](#3-確定済みの英語用語)
  - [4. 使用禁止・廃止表記](#4-使用禁止廃止表記)
  - [5. ユーザー決定待ち](#5-ユーザー決定待ち)
  - [6. 曖昧語を避ける](#6-曖昧語を避ける)

## 1. 識別子の原則

1. 非英語の麻雀用語に対応する確立済み中国語用語がある場合、声調記号を除いたピンインを使う。
2. 日本語のローマ字表記と、統一されていない英訳語は使わない。
3. 麻雀固有の対応語がない技術概念は英語を使う。中国語の語を造らない。
4. 新しい麻雀用語が必要な場合、先に「ユーザー決定待ち」表へ行を追加する。識別子欄はユーザーが決めるまで空欄とし、実装を先行しない。
5. Rust の型・variant は PascalCase、field・function・module は snake_case に機械変換する。規範形自体は小文字のピンインで記録する。
6. `Round` は麻雀の「局」専用とする。「節」は `Matchday` とする。
7. 外部formatやcrateのkebab-case IDは指定表記を保ち、RustのtypeはPascalCase、moduleはsnake_caseへ変換する。

`round-robin`、`round trip`、scheduler の `weighted round-robin` は一般的な英語・アルゴリズム名であり、麻雀の `Round` とは別である。

## 2. 確定済みの麻雀用語

| 日本語での説明 | 原語 | 規範形 | Rust 型・variant 例 | 根拠 |
|---|---|---|---|---|
| 局 | — | `Round` | `Round`, `RoundId`, `RoundResult` | ユーザー指定の一般的英語 |
| 手牌の門前部分 | 兵牌 | `bingpai` | `Bingpai` | ユーザー指定 |
| 副露 | 副露 | `fulu` | `Fulu`, `FuluCall` | ユーザー指定 |
| 向聴 | 向聴 | `xiangting` | `XiangtingPort`, `XiangtingResult` | 採用 crate とユーザー指定方針 |
| 和了 | 和了 | `hule` | `HuleContext`, `HuleEvaluation` | 採用予定 crate とユーザー指定方針 |
| 立直 | 立直 | `lizhi` | `LizhiState`, `LizhiDeclared` | プロジェクト名・既存方針 |

### 2.1 牌・行為・進行

以下はユーザー確認済みの規範形である。`tile` は関連 crate や先行実装との整合を優先して英語を採用する明示的な例外である。

| 日本語での説明 | 原語・由来 | 規範形 | Rust 型・variant 例 |
|---|---|---|---|
| 牌種（赤牌を区別する37種類） | 英語（例外） | `tile` | `TileKind` |
| 数牌（赤五を含む萬子・筒子・索子） | 数牌 | `shupai` | `TileKind::is_shupai` |
| 字牌（風牌・三元牌） | 字牌 | `zipai` | `TileKind::is_zipai` |
| 牌山 | 壁牌 | `bipai` | `Bipai` |
| 配牌 | 起牌 | `qipai` | `Bipai::qipai` |
| 摸牌・ツモ動作 | 自摸 | `zimo` | `Zimo` |
| 打牌 | 打牌 | `dapai` | `Dapai` |
| 摸切・ツモ切り | 摸切 | `moqie` | `Moqie`、`moqie: bool` |
| 手出し | 手切 | `shouqie` | `Shouqie` |
| チー | 吃 | `chi` | `Chi` |
| ポン | 碰 | `peng` | `Peng` |
| 喰い替え | 食替 | `shiti` | `Shiti`, `shiti` |
| 暗槓 | 暗槓 | `angang` | `Angang` |
| 大明槓 | 大明槓 | `daminggang` | `Daminggang` |
| 加槓 | 加槓 | `jiagang` | `Jiagang` |
| ロン | 栄 | `rong` | `Rong` |
| 荒牌平局 | 荒牌平局 | `huangpai_pingju` | `HuangpaiPingju` |
| 北抜き | 抜北 | `babei` | `Babei` |
| 王牌 | 王牌 | `wangpai` | `Wangpai` |
| 嶺上牌からの補充ツモ・嶺上ツモ | 嶺上 | `lingshang_zimo` | `LingshangZimo` |
| 宝牌・ドラ | 宝牌 | `baopai` | `Baopai` |
| 里宝牌・裏ドラ | 里宝牌 | `li_baopai` | `LiBaopai` |
| 紅宝牌・赤ドラ | 紅宝牌 | `hong_baopai` | `HongBaopai` |
| 抜北宝牌・抜きドラ | 抜北宝牌 | `babei_baopai` | `BabeiBaopai` |
| 場 | 場 | `chang` | `Chang` |
| 本場 | 本 | `ben` | `Ben` |
| 立直棒・供託 | 立直棒 | `lizhibang` | `Lizhibang` |
| 親・荘家 | 荘家 | `zhuangjia` | `Zhuangjia` |
| 子・散家 | 散家 | `sanjia` | `Sanjia` |
| 場風 | 圏風牌 | `quanfengpai` | `Quanfengpai` |
| 自風 | 門風牌 | `menfengpai` | `Menfengpai` |
| 河・捨て牌列 | 河 | `he` | `He` |
| 捨て牌 | 死牌 | `sipai` | `Sipai`, `SipaiIndex` |
| 責任払い | 包 | `bao` | `Bao` |

#### `TileKind` variantとcompact notation

| 対象 | Rust variant | Compact notation |
|---|---|---|
| 萬子1〜9 | `M1`〜`M9` | `1m`〜`9m` |
| 赤五萬 | `M0` | `0m` |
| 筒子1〜9 | `P1`〜`P9` | `1p`〜`9p` |
| 赤五筒 | `P0` | `0p` |
| 索子1〜9 | `S1`〜`S9` | `1s`〜`9s` |
| 赤五索 | `S0` | `0s` |
| 東 | `Z1`（comment: `dong`） | `1z` |
| 南 | `Z2`（comment: `nan`） | `2z` |
| 西 | `Z3`（comment: `xi`） | `3z` |
| 北 | `Z4`（comment: `bei`） | `4z` |
| 白 | `Z5`（comment: `bai`） | `5z` |
| 發 | `Z6`（comment: `fa`） | `6z` |
| 中 | `Z7`（comment: `zhong`） | `7z` |

## 3. 確定済みの英語用語

麻雀固有の用語ではない architecture/competition 概念に使う。

| 日本語での説明 | 識別子 | 意味 |
|---|---|---|
| 座席 | `Seat` | 卓内の位置。麻雀用語の翻字ではなく汎用の位置概念として扱う。 |
| ユーザー設定 | `RuleSet` | ユーザーが構築する、または入力adapterが読み込む未検証のルール設定。 |
| 観測 | `Observation` | 特定 seat に合法的に見える情報だけの model 入力。 |
| 合法手 | `LegalActionSet` | ある意思決定点で受理可能な action の有限集合。 |

## 4. 使用禁止・廃止表記

| 表記 | 理由 | 代替 |
|---|---|---|
| `Hand`（局の意味） | 一般的な `Round` と競合し、手牌の意味とも曖昧 | `Round` |
| `Round`（節の意味） | `Round` は局専用 | `Matchday` |
| `ConcealedHand`, `ClosedHand` | 英訳が統一されず、手牌全体との境界も曖昧 | `bingpai` |
| `Furo`, `Fuuro`, `Meld`（副露の意味） | ローマ字・英訳の表記揺れ | `fulu` |
| `Shanten` | 日本語ローマ字 | `xiangting` |
| `WinEvaluation`（和了評価の意味） | 対応する麻雀用語がある | `hule` 系識別子 |
| `Riichi` | 日本語ローマ字 | `lizhi` |

既存文献や外部 API の固有名を引用する場合は原表記を保ってよいが、LizhiSim の識別子として再利用しない。

## 5. ユーザー決定待ち

現在、決定待ちの用語はない。新しい麻雀固有概念が必要になった時点で、識別子欄を空欄にした表をこの節へ追加し、ユーザーの決定を待つ。

## 6. 曖昧語を避ける

- 英語の `round` を日程単位の意味で使わない。一般アルゴリズム名を除き、大文字小文字にかかわらず局を意味する。
