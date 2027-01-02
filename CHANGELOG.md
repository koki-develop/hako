# Changelog

## [0.39.0](https://github.com/koki-develop/hako/compare/v0.38.0...v0.39.0) (2027-01-02)


### 新機能

* 書いた文を Claude で翻訳するウィンドウを追加 ([#442](https://github.com/koki-develop/hako/issues/442)) ([66af679](https://github.com/koki-develop/hako/commit/66af6792af018a8da0caa986dec23a0b61fa7301))

## [0.38.0](https://github.com/koki-develop/hako/compare/v0.37.1...v0.38.0) (2027-01-02)


### 新機能

* ⌘K の一覧を文字で絞り込めるようにする ([#438](https://github.com/koki-develop/hako/issues/438)) ([cfa6ed6](https://github.com/koki-develop/hako/commit/cfa6ed672f7fa89f8510475f758ceb4ce6f579f5))
* 絵文字と記号を探して貼り付けられるようにする ([#427](https://github.com/koki-develop/hako/issues/427)) ([0b27162](https://github.com/koki-develop/hako/commit/0b27162a71f2108156e2eb744174aa1cd5a6671a))


### 修正

* Bot の質問の通知を出していなければ、終了時に片付けを待たない ([#423](https://github.com/koki-develop/hako/issues/423)) ([cafc1ac](https://github.com/koki-develop/hako/commit/cafc1acfff92d400bf5c659d1032ef5ae8fd5edb))
* Bots で /code-review などのスキルの返事が、表示されなかったり開き直すと消えたりするのを直す ([#429](https://github.com/koki-develop/hako/issues/429)) ([3bd48d7](https://github.com/koki-develop/hako/commit/3bd48d7279f011e9bd521798027704d60d5aba96))
* Bots で /code-review などのスキルを止めても、送った文が会話に残る ([#432](https://github.com/koki-develop/hako/issues/432)) ([210d54d](https://github.com/koki-develop/hako/commit/210d54d03beb6feb8d0f346dd96b6cb840e9a6dc))
* Mac が混んでいても、設定などのウィンドウが遅れずに開く ([#422](https://github.com/koki-develop/hako/issues/422)) ([fe81ea2](https://github.com/koki-develop/hako/commit/fe81ea2cc96df25c885d80389058bd8c5d514770))
* ウィンドウを開いた直後に中身が一瞬消えないようにする ([#439](https://github.com/koki-develop/hako/issues/439)) ([b816b09](https://github.com/koki-develop/hako/commit/b816b098bd79895df68c320ad5000034a7e6f3be))
* エラーの文言を「〜に失敗しました」にそろえる ([#437](https://github.com/koki-develop/hako/issues/437)) ([109e65c](https://github.com/koki-develop/hako/commit/109e65c059e76cf5fd912a0534072768d5dc251d))
* 絵文字の検索で、思い浮かべるものが先頭に出るようにする ([#433](https://github.com/koki-develop/hako/issues/433)) ([8a04f4e](https://github.com/koki-develop/hako/commit/8a04f4eafa26bb83095e98110f03d9e7b4c81a89))

## [0.37.1](https://github.com/koki-develop/hako/compare/v0.37.0...v0.37.1) (2027-01-01)


### 修正

* Bots で /config などのコマンドの結果を改行のとおりに表示する ([#410](https://github.com/koki-develop/hako/issues/410)) ([c21bfab](https://github.com/koki-develop/hako/commit/c21bfab6f8de2cd65e49f24da9b72cfe4da1f77f))
* Bots でほかの Bot の返事待ちと「返事は届きませんでした」を表示しない ([#412](https://github.com/koki-develop/hako/issues/412)) ([7832b17](https://github.com/koki-develop/hako/commit/7832b17909f092a00084a756cfd31ddd1e93481f))
* Bots の入力欄の点滅カーソルを文字と同じ高さにする ([#413](https://github.com/koki-develop/hako/issues/413)) ([3d8ca3d](https://github.com/koki-develop/hako/commit/3d8ca3ddf4dc0f85dbfd3a7284809d9afd25be53))
* 書式つきの文字をコピーしたとき、クリップボード履歴に残らないことがあるのを直す ([#418](https://github.com/koki-develop/hako/issues/418)) ([b985d82](https://github.com/koki-develop/hako/commit/b985d82f40abfe4a9bceecbb348cc1ac195cf0d8))

## [0.37.0](https://github.com/koki-develop/hako/compare/v0.36.0...v0.37.0) (2026-12-31)


### 新機能

* メニューや行の開閉に短い動きを付け、何がどこから出たか分かるようにする ([#403](https://github.com/koki-develop/hako/issues/403)) ([e391441](https://github.com/koki-develop/hako/commit/e3914418c5ae00dd1011f8a005c6d1c066341dc3))

## [0.36.0](https://github.com/koki-develop/hako/compare/v0.35.0...v0.36.0) (2026-12-30)


### 新機能

* Bot がほかの Bot にメッセージを送信して返事を受け取れるようにする ([#393](https://github.com/koki-develop/hako/issues/393)) ([9f8c40f](https://github.com/koki-develop/hako/commit/9f8c40fadeb8aeeda06d54ff1dca439baa9b16fa))
* Bot のスケジュールを設定で確認、停止、削除できるようにする ([#395](https://github.com/koki-develop/hako/issues/395)) ([6d2d434](https://github.com/koki-develop/hako/commit/6d2d4349f44660dfe46d8c8ed340e8901ce52049))
* ボタンやスイッチではカーソルを指の形、一覧やメニューの行では矢印にする ([#397](https://github.com/koki-develop/hako/issues/397)) ([b9b9f35](https://github.com/koki-develop/hako/commit/b9b9f354045ebe3afb6a5e64664727821d98b951))
* 決めた時刻に Bot が作業を始められるようにする ([#394](https://github.com/koki-develop/hako/issues/394)) ([e8b7512](https://github.com/koki-develop/hako/commit/e8b7512ee0b4175da85c1d34fbbfe968c1f46389))


### 修正

* Hako を開き直しても Bot のタイマーが消えないようにする ([#396](https://github.com/koki-develop/hako/issues/396)) ([5aea82b](https://github.com/koki-develop/hako/commit/5aea82bb5cf8394a9b70aa3cc35b2101b87e9dea))
* ほかの Claude Code からのメッセージで Bot が動き出さないようにする ([#391](https://github.com/koki-develop/hako/issues/391)) ([aa45231](https://github.com/koki-develop/hako/commit/aa452318339fe43d43107870c56d4faf4fd7be2b))

## [0.35.0](https://github.com/koki-develop/hako/compare/v0.34.1...v0.35.0) (2026-12-30)


### 新機能

* ワーカーの会話で、Bot からの指示を1行で表示する ([#390](https://github.com/koki-develop/hako/issues/390)) ([1935ca6](https://github.com/koki-develop/hako/commit/1935ca6772e19452c1b069e805483cf11db970dc))
* 全体の色を黒と白にそろえ、青を未読や返事待ちの目印だけに使う ([#379](https://github.com/koki-develop/hako/issues/379)) ([1b14878](https://github.com/koki-develop/hako/commit/1b148780162bc3e9ba5943b3ba79d1980d99f1c1))


### 修正

* Bots で変換が途中で切れる、読み上げが表を飛ばす、読んでいた場所から飛ぶ不具合を直す ([#389](https://github.com/koki-develop/hako/issues/389)) ([b481b51](https://github.com/koki-develop/hako/commit/b481b515dc26501f984b81fdf83613b0a52d1437))
* タイマーや予定を使った Bot がいても、アップデートのあとに Bot が新しくなる ([#388](https://github.com/koki-develop/hako/issues/388)) ([0b720a0](https://github.com/koki-develop/hako/commit/0b720a0bcfcae92450c1cee169a6c9645c64521c))

## [0.34.1](https://github.com/koki-develop/hako/compare/v0.34.0...v0.34.1) (2026-12-29)


### 修正

* Bots の通知を「〜を求めています」にそろえる ([#377](https://github.com/koki-develop/hako/issues/377)) ([c7874a8](https://github.com/koki-develop/hako/commit/c7874a8f963abac29709d5b8ef5997ccd676fa09))

## [0.34.0](https://github.com/koki-develop/hako/compare/v0.33.0...v0.34.0) (2026-12-29)


### 新機能

* 再起動やアップデートの前に開いていた Bots のウィンドウを開き直す ([#373](https://github.com/koki-develop/hako/issues/373)) ([dd1c474](https://github.com/koki-develop/hako/commit/dd1c4744538f2ce3895ec33c3ba07609997d1223))


### 修正

* 再起動やアップデートのあとに、ワーカーの質問が出ないことがあるのを直す ([#374](https://github.com/koki-develop/hako/issues/374)) ([3d9dd9d](https://github.com/koki-develop/hako/commit/3d9dd9dca147e34d55aedbf0595469a9bb01d22e))

## [0.33.0](https://github.com/koki-develop/hako/compare/v0.32.0...v0.33.0) (2026-12-28)


### 新機能

* Bots の会話の一番下に戻るボタンを追加 ([#371](https://github.com/koki-develop/hako/issues/371)) ([67d24fa](https://github.com/koki-develop/hako/commit/67d24fab62877d82583ce67df726f3ca4ededf19))

## [0.32.0](https://github.com/koki-develop/hako/compare/v0.31.0...v0.32.0) (2026-12-28)


### 新機能

* 返事を待っているワーカーと Bot を一覧で分かるようにする ([#369](https://github.com/koki-develop/hako/issues/369)) ([d6b2c4c](https://github.com/koki-develop/hako/commit/d6b2c4c26a006e04f7ac1317fd8e5e5d5f1726c8))

## [0.31.0](https://github.com/koki-develop/hako/compare/v0.30.0...v0.31.0) (2026-12-28)


### 新機能

* Bots のメッセージが0件のときも入力欄を下に表示する ([#367](https://github.com/koki-develop/hako/issues/367)) ([4faf7a2](https://github.com/koki-develop/hako/commit/4faf7a23d53128662e8fc97622a2f677c6c89195))

## [0.30.0](https://github.com/koki-develop/hako/compare/v0.29.0...v0.30.0) (2026-12-28)


### 新機能

* Bots の「+」を押すとメニューを表示する ([#365](https://github.com/koki-develop/hako/issues/365)) ([0f8be58](https://github.com/koki-develop/hako/commit/0f8be5876f790028a8908ca152a5a022ec4a9f44))

## [0.29.0](https://github.com/koki-develop/hako/compare/v0.28.0...v0.29.0) (2026-12-26)


### 新機能

* 作業中の Bot を止めずに Hako を再起動、アップデートできるようにする ([#363](https://github.com/koki-develop/hako/issues/363)) ([435b48e](https://github.com/koki-develop/hako/commit/435b48e97a3d8b530295349587a6c4ff9028e2ac))

## [0.28.0](https://github.com/koki-develop/hako/compare/v0.27.0...v0.28.0) (2026-12-26)


### 新機能

* 作業の途中で止まった Bot を「再開」で続けられるようにする ([#359](https://github.com/koki-develop/hako/issues/359)) ([c23a63d](https://github.com/koki-develop/hako/commit/c23a63df89664891f335b571df05c9f72411b4a9))

## [0.27.0](https://github.com/koki-develop/hako/compare/v0.26.0...v0.27.0) (2026-12-26)


### 新機能

* Bot が決まったことや調べたことをメモに残し、あとの会話で使う ([#354](https://github.com/koki-develop/hako/issues/354)) ([871ff2c](https://github.com/koki-develop/hako/commit/871ff2cd2799cf74903e730ff1353e8fdd6e1a29))
* hook にブロックされたメッセージを入力欄に戻し、理由を表示 ([#356](https://github.com/koki-develop/hako/issues/356)) ([35bd59f](https://github.com/koki-develop/hako/commit/35bd59f030e07e2a9a752399c4c5b78415da1537))
* MCP サーバーからの質問に Bots で答えられるようにする ([#351](https://github.com/koki-develop/hako/issues/351)) ([16b3afc](https://github.com/koki-develop/hako/commit/16b3afc419b577d4f52497a32c7c2d80f5eb4dc7))

## [0.26.0](https://github.com/koki-develop/hako/compare/v0.25.0...v0.26.0) (2026-12-26)


### 新機能

* Bot のコマンドに2行目以降があるとき「…」を表示 ([#348](https://github.com/koki-develop/hako/issues/348)) ([28a08d3](https://github.com/koki-develop/hako/commit/28a08d37055af7ef7e5db6b8cfa41e090b8acb31))
* Bot の返答に表示できない部分があるときに知らせる ([#346](https://github.com/koki-develop/hako/issues/346)) ([18a92fa](https://github.com/koki-develop/hako/commit/18a92fa4208ede55c99c3897ef49db79c6fd620e))

## [0.25.0](https://github.com/koki-develop/hako/compare/v0.24.0...v0.25.0) (2026-12-26)


### 新機能

* Bot のアイコンがまばたきし、返事が終わると動くように変更 ([#337](https://github.com/koki-develop/hako/issues/337)) ([4858c59](https://github.com/koki-develop/hako/commit/4858c59edd6e4a4d4fb5f1c35f318562db90e18e))

## [0.24.0](https://github.com/koki-develop/hako/compare/v0.23.0...v0.24.0) (2026-12-26)


### Features

* ask before something is lost in one way in every window ([#340](https://github.com/koki-develop/hako/issues/340)) ([92e49ef](https://github.com/koki-develop/hako/commit/92e49ef5b1a769af93000d18d69fc23b7074b5fa))
* tell buttons from fields, and have every button react to a press ([#341](https://github.com/koki-develop/hako/issues/341)) ([d95e955](https://github.com/koki-develop/hako/commit/d95e95567ac79a40dd5258ed213fa97456f56806))

## [0.23.0](https://github.com/koki-develop/hako/compare/v0.22.0...v0.23.0) (2026-12-26)


### Features

* have the answers of the Bots come in sight smoothly ([#331](https://github.com/koki-develop/hako/issues/331)) ([2f18e9d](https://github.com/koki-develop/hako/commit/2f18e9d1f904bffcb55e4c75a92eb86c5056d1a8))


### Bug Fixes

* switch back to the window used just before, even right after changing apps ([#334](https://github.com/koki-develop/hako/issues/334)) ([372b021](https://github.com/koki-develop/hako/commit/372b021fd0a84f25ea3cb860684ba7f44a46ccbf))

## [0.22.0](https://github.com/koki-develop/hako/compare/v0.21.0...v0.22.0) (2026-12-25)


### Features

* look for an update and update Hako from the launcher ([#323](https://github.com/koki-develop/hako/issues/323)) ([d637e9e](https://github.com/koki-develop/hako/commit/d637e9e4764055ec0e7f9a8a39a2942118008b25))


### Bug Fixes

* keep the keyboard in the box when empty space in the window of the Bots is pressed ([#325](https://github.com/koki-develop/hako/issues/325)) ([3d08fa2](https://github.com/koki-develop/hako/commit/3d08fa28042127c85bdc60b99ded5a7cd185c847))
* make the hint after a command, and with Increase Contrast the edges of the box, easier to see ([#324](https://github.com/koki-develop/hako/issues/324)) ([83988fa](https://github.com/koki-develop/hako/commit/83988fa787483fafc583b8d859c425211b453603))
* paste from the launcher into the windows of Hako too ([#329](https://github.com/koki-develop/hako/issues/329)) ([e822b17](https://github.com/koki-develop/hako/commit/e822b172990b4958ad594b6166e604577aac8e09))

## [0.21.0](https://github.com/koki-develop/hako/compare/v0.20.0...v0.21.0) (2026-12-25)


### Features

* ask before Hako uses Claude Code, and add a switch for the AI features ([#312](https://github.com/koki-develop/hako/issues/312)) ([79661b6](https://github.com/koki-develop/hako/commit/79661b6c6091a0e11a4d8026800bb72184028043))
* show the Bots with the cardboard box in the launcher and in macOS ([#311](https://github.com/koki-develop/hako/issues/311)) ([2c4b41c](https://github.com/koki-develop/hako/commit/2c4b41cd851b176a37b165a38b8b78c08707d93e))


### Bug Fixes

* do not go two windows on when a busy Mac is slow to begin the list ([#315](https://github.com/koki-develop/hako/issues/315)) ([e062769](https://github.com/koki-develop/hako/commit/e062769e306aa7e43ce2d32e03ea41e13bce1d6b))

## [0.20.0](https://github.com/koki-develop/hako/compare/v0.19.0...v0.20.0) (2026-12-25)


### Features

* have a Bot make and change Bots ([#303](https://github.com/koki-develop/hako/issues/303)) ([eac5d49](https://github.com/koki-develop/hako/commit/eac5d497ec5feefaf05ac27a38f438cbf1aa131e))

## [0.19.0](https://github.com/koki-develop/hako/compare/v0.18.0...v0.19.0) (2026-12-25)


### Features

* say above the conversation with a worker whose it is ([#301](https://github.com/koki-develop/hako/issues/301)) ([9d67a07](https://github.com/koki-develop/hako/commit/9d67a07f943989c96c613eb60eca9e9b34dbe217))
* show what goes between a Bot and its workers in its conversation ([#299](https://github.com/koki-develop/hako/issues/299)) ([a7d273f](https://github.com/koki-develop/hako/commit/a7d273f7fe870faa8b3516ac7994443bd3271eb3))

## [0.18.0](https://github.com/koki-develop/hako/compare/v0.17.0...v0.18.0) (2026-12-25)


### Features

* make the conversation the darkest part of the Bots window in dark mode ([#300](https://github.com/koki-develop/hako/issues/300)) ([e83d789](https://github.com/koki-develop/hako/commit/e83d789e1666bd761e213025496cf6e8b83dabb3))

## [0.17.0](https://github.com/koki-develop/hako/compare/v0.16.0...v0.17.0) (2026-12-25)


### Features

* change the shade of all that can be pressed in the window of the Bots ([#294](https://github.com/koki-develop/hako/issues/294)) ([8b7ac83](https://github.com/koki-develop/hako/commit/8b7ac8389d5f22417ff64f361a8d6789abeda4e3))

## [0.16.0](https://github.com/koki-develop/hako/compare/v0.15.0...v0.16.0) (2026-12-25)


### Features

* change the name, the mark and the CLAUDE.md of a Bot in its settings ([#287](https://github.com/koki-develop/hako/issues/287)) ([cc1c515](https://github.com/koki-develop/hako/commit/cc1c5150260c07ba2af635f61e675e5d556dafec))
* choose the mark of a new Bot ([#267](https://github.com/koki-develop/hako/issues/267)) ([5dd53ec](https://github.com/koki-develop/hako/commit/5dd53ecd3e5082dcfc64b133b7d68ec40a6b4bcb))
* give the corners of the windows five sizes, by what each part is for ([#282](https://github.com/koki-develop/hako/issues/282)) ([87aa587](https://github.com/koki-develop/hako/commit/87aa587a3419d5f2c7673940efadd24d3aa85e49))
* install an extension from the file it comes in ([#273](https://github.com/koki-develop/hako/issues/273)) ([076ed07](https://github.com/koki-develop/hako/commit/076ed07832973fc7b57e2177c16b2f256ae15f21))
* open and close every Bot in the list, and say when one has no workers ([#281](https://github.com/koki-develop/hako/issues/281)) ([4f648d1](https://github.com/koki-develop/hako/commit/4f648d1f91f89d87619ddcd6cb1db4ffea9da9ff))
* say that a Bot updated its memory ([#277](https://github.com/koki-develop/hako/issues/277)) ([7f94d26](https://github.com/koki-develop/hako/commit/7f94d26fdb6962a29856e7b1613a081ba391de6e))
* show what a Bot remembers in its settings, and delete it there ([#288](https://github.com/koki-develop/hako/issues/288)) ([55a8dce](https://github.com/koki-develop/hako/commit/55a8dce55537da1023b62f924359ba251eded696))
* uninstall an extension from the launcher ([#270](https://github.com/koki-develop/hako/issues/270)) ([e27ad4f](https://github.com/koki-develop/hako/commit/e27ad4fa6b2a380e1578be48e41e5adfd059e54e))


### Bug Fixes

* have a Bot know its new name from the next message on ([#278](https://github.com/koki-develop/hako/issues/278)) ([274ad9f](https://github.com/koki-develop/hako/commit/274ad9f83a72fc7e1cb29434cafe1702339473c5))
* have the launcher show by itself after a slow start ([#275](https://github.com/koki-develop/hako/issues/275)) ([bcec012](https://github.com/koki-develop/hako/commit/bcec012949c2ee469a2b0e87d7043c8f41871ccc))
* name pasting 貼り付け and 書式なしで貼り付け ([#291](https://github.com/koki-develop/hako/issues/291)) ([ac68d4d](https://github.com/koki-develop/hako/commit/ac68d4da1e705d0c5343b2bbb4dfa22400423cea))
* reword eight labels and descriptions in the words Mac apps use ([#268](https://github.com/koki-develop/hako/issues/268)) ([46a883e](https://github.com/koki-develop/hako/commit/46a883eec40561de52f128354474be76774c7671))
* say the rest of the labels and messages in the words Mac apps use ([#274](https://github.com/koki-develop/hako/issues/274)) ([0925c83](https://github.com/koki-develop/hako/commit/0925c839a95fe34ed80a432950da63e40c5fd1b4))
* show the Bots as Bots in the launcher ([#272](https://github.com/koki-develop/hako/issues/272)) ([858a1a8](https://github.com/koki-develop/hako/commit/858a1a8f6a70796af7855f44e7faed01092dc239))
* show the hand over all that can be pressed in the window of the Bots ([#271](https://github.com/koki-develop/hako/issues/271)) ([0e8ab12](https://github.com/koki-develop/hako/commit/0e8ab121a7ad4c7fc83fdf5b5b41b75551a01e10))

## [0.15.0](https://github.com/koki-develop/hako/compare/v0.14.1...v0.15.0) (2026-12-24)


### Features

* find extensions in the launcher and use them on a screen of their own ([#252](https://github.com/koki-develop/hako/issues/252)) ([00dda69](https://github.com/koki-develop/hako/commit/00dda6934785c33ed1c0511b72f4aec143e42387))
* go back from the clipboard history to the search it was chosen in ([#235](https://github.com/koki-develop/hako/issues/235)) ([4b7283d](https://github.com/koki-develop/hako/commit/4b7283d9759f11d18aecf6fa58677f0520396e37))
* paste from the clipboard history into the input of the launcher ([#236](https://github.com/koki-develop/hako/issues/236)) ([ecfd608](https://github.com/koki-develop/hako/commit/ecfd6085a9c00cc3b2d404b89ed68f784b2f30fb))


### Bug Fixes

* give no keyboard to a panel that is out of sight ([#261](https://github.com/koki-develop/hako/issues/261)) ([7922ecc](https://github.com/koki-develop/hako/commit/7922ecc35a30cfc01be375fbca1c75dd747cf375))
* show Hako's menu bar when a notice opens the window of the Bots ([#258](https://github.com/koki-develop/hako/issues/258)) ([d8ee431](https://github.com/koki-develop/hako/commit/d8ee431da5906247bfba3d82f1a9e2d0d71e1009))

## [0.14.1](https://github.com/koki-develop/hako/compare/v0.14.0...v0.14.1) (2026-12-24)


### Bug Fixes

* go to a window that is clicked as its picture comes ([#234](https://github.com/koki-develop/hako/issues/234)) ([83f338d](https://github.com/koki-develop/hako/commit/83f338d051eb223677f0efb2282fe6aa2a97a2b7))
* have VoiceOver say the keys beside the actions in words ([#212](https://github.com/koki-develop/hako/issues/212)) ([d9dba2a](https://github.com/koki-develop/hako/commit/d9dba2a6ce09ed3444ebd6fc3db9cdb76beb4a42))
* keep what has a hotkey in sight, however long the keys are ([#210](https://github.com/koki-develop/hako/issues/210)) ([98aed96](https://github.com/koki-develop/hako/commit/98aed968a559d41660af448b24900617aeef52cd))
* show the launcher sooner after Hako starts ([#225](https://github.com/koki-develop/hako/issues/225)) ([b8e49a7](https://github.com/koki-develop/hako/commit/b8e49a792a9e65f1d075d3c8cbc2dbce18767e03))

## [0.14.0](https://github.com/koki-develop/hako/compare/v0.13.0...v0.14.0) (2026-12-24)


### Features

* give the Bots new marks, someone who looks out of a box ([#243](https://github.com/koki-develop/hako/issues/243)) ([afe44c7](https://github.com/koki-develop/hako/commit/afe44c711608ff9e7785e203377781ed462dc472))
* go to a worker from the conversation with its Bot ([#240](https://github.com/koki-develop/hako/issues/240)) ([5993b07](https://github.com/koki-develop/hako/commit/5993b072a034fc43726731e661da30a465ed5f33))


### Bug Fixes

* go on at once after the user signed in to Claude ([#242](https://github.com/koki-develop/hako/issues/242)) ([f9bce14](https://github.com/koki-develop/hako/commit/f9bce14866262a8a6ca84f5b9096c22bf1f839ed))
* tell the end of an image that is attached for a Bot by its parts ([#241](https://github.com/koki-develop/hako/issues/241)) ([bd5d480](https://github.com/koki-develop/hako/commit/bd5d480e172bfe98af9e935558bf66e3aa8d8646))

## [0.13.0](https://github.com/koki-develop/hako/compare/v0.12.0...v0.13.0) (2026-12-24)


### Features

* talk to Bots that work with Claude Code ([#229](https://github.com/koki-develop/hako/issues/229)) ([f5edcd2](https://github.com/koki-develop/hako/commit/f5edcd29510bff91f6f1d3ddc28faeebfd4412a0))


### Bug Fixes

* have VoiceOver say every hotkey in words ([#203](https://github.com/koki-develop/hako/issues/203)) ([3d2d20c](https://github.com/koki-develop/hako/commit/3d2d20cd9cfb75e8bf29b1f01ffd530332faca21))

## [0.12.0](https://github.com/koki-develop/hako/compare/v0.11.0...v0.12.0) (2026-12-24)


### Features

* show that something was copied ([#181](https://github.com/koki-develop/hako/issues/181)) ([9344e28](https://github.com/koki-develop/hako/commit/9344e2868654e84ce773d01e5e3f1fa6b39adbc6))
* show the hotkey of the selected item in the launcher ([#180](https://github.com/koki-develop/hako/issues/180)) ([4056c6a](https://github.com/koki-develop/hako/commit/4056c6ad31e3b1a79ccfead14993c57cfcc9ecd9))

## [0.11.0](https://github.com/koki-develop/hako/compare/v0.10.0...v0.11.0) (2026-12-24)


### Features

* move the window in front from the search of the launcher ([#171](https://github.com/koki-develop/hako/issues/171)) ([0c23264](https://github.com/koki-develop/hako/commit/0c23264c5022cc276e3565bfc6c8d0da3ead10da))


### Bug Fixes

* uninstall an app without macOS saying that it stopped Hako ([#179](https://github.com/koki-develop/hako/issues/179)) ([15ceaa9](https://github.com/koki-develop/hako/commit/15ceaa9624ed2d473469ab1df1632b3f7744b8ab))

## [0.10.0](https://github.com/koki-develop/hako/compare/v0.9.0...v0.10.0) (2026-12-24)


### Features

* go back in the first start, and show how far it is ([#152](https://github.com/koki-develop/hako/issues/152)) ([15b0243](https://github.com/koki-develop/hako/commit/15b0243f553c7e99746c3b09f6aa322ebc6ad837))
* move the window in front to a half of the display with a hotkey ([#139](https://github.com/koki-develop/hako/issues/139)) ([4b21132](https://github.com/koki-develop/hako/commit/4b211324613ef56766b9db094cd5493ee6ca0d27))
* remove a hotkey without choosing one, and show the keys held ([#151](https://github.com/koki-develop/hako/issues/151)) ([ff8db04](https://github.com/koki-develop/hako/commit/ff8db048ee4267d1d6cf1186bee98ca7045dca48))
* switch between windows with Option+Tab ([#136](https://github.com/koki-develop/hako/issues/136)) ([9c36b0f](https://github.com/koki-develop/hako/commit/9c36b0f69d931f7a00261f06629a38a9168762f6))

## [0.9.0](https://github.com/koki-develop/hako/compare/v0.8.0...v0.9.0) (2026-12-24)


### Features

* always list the apps in the settings by name ([#149](https://github.com/koki-develop/hako/issues/149)) ([03443a3](https://github.com/koki-develop/hako/commit/03443a3e70fadab455d90c622de64d8d100b7c46))
* give an app a hotkey from the launcher ([#133](https://github.com/koki-develop/hako/issues/133)) ([996bb58](https://github.com/koki-develop/hako/commit/996bb58287be42f29a9b2dcce4d13ba041c95372))
* let the user choose how long the clipboard history is kept ([#143](https://github.com/koki-develop/hako/issues/143)) ([746574b](https://github.com/koki-develop/hako/commit/746574b7fe30ad72d78fa7a05c195160ef821653))
* make a file of the log from the settings ([#137](https://github.com/koki-develop/hako/issues/137)) ([d941298](https://github.com/koki-develop/hako/commit/d941298fbfdd6de3000ba3b7f2aa08d9b5dba8e6))
* paste the answer to a calculation with Command+Enter ([#129](https://github.com/koki-develop/hako/issues/129)) ([6336b58](https://github.com/koki-develop/hako/commit/6336b589ef5c8337c1bfa49fa60c16f262616abd))
* show the actions outside the launcher, and its keys at the bottom ([#146](https://github.com/koki-develop/hako/issues/146)) ([f5fd5e1](https://github.com/koki-develop/hako/commit/f5fd5e1b9997bfef31d416a5b1aa88b3b23c6f4c))
* uninstall an app from the launcher with Command+K ([#128](https://github.com/koki-develop/hako/issues/128)) ([20eb620](https://github.com/koki-develop/hako/commit/20eb6206d8876af34831219c952a32919e2e9a4c))


### Bug Fixes

* answer a calculation however busy the Mac is ([#153](https://github.com/koki-develop/hako/issues/153)) ([1f3c316](https://github.com/koki-develop/hako/commit/1f3c3168c204e63f773249dee5619b5c0f6d2841))
* calculate powers with decimals in a few milliseconds ([#157](https://github.com/koki-develop/hako/issues/157)) ([4831e07](https://github.com/koki-develop/hako/commit/4831e079c1e2354c37a9526577b94ff019a2e55e))
* quit an app that runs from its own folder ([#144](https://github.com/koki-develop/hako/issues/144)) ([b92bcdb](https://github.com/koki-develop/hako/commit/b92bcdb1530c603ad15669afe7b46332a3c6781d))
* remove the settings of Hako with `brew uninstall --zap` ([#155](https://github.com/koki-develop/hako/issues/155)) ([7cc03f6](https://github.com/koki-develop/hako/commit/7cc03f60c70f085d75990efd0f76e37555c83e86))
* say what to do at each step to a permission, and close once it is given ([#150](https://github.com/koki-develop/hako/issues/150)) ([80e01b3](https://github.com/koki-develop/hako/commit/80e01b31966ff330aa1b8856f0431e7331037e6c))

## [0.8.0](https://github.com/koki-develop/hako/compare/v0.7.0...v0.8.0) (2026-12-23)


### Features

* open the clipboard history with Shift+Command+V and from the launcher ([#126](https://github.com/koki-develop/hako/issues/126)) ([cafb593](https://github.com/koki-develop/hako/commit/cafb5930d2d12179a44ada781642bb7b38fccc84))


### Bug Fixes

* have VoiceOver say that nothing is found ([#131](https://github.com/koki-develop/hako/issues/131)) ([5a73585](https://github.com/koki-develop/hako/commit/5a73585e11262588cde533cc9a3426e8bcbce969))

## [0.7.0](https://github.com/koki-develop/hako/compare/v0.6.0...v0.7.0) (2026-12-23)


### Features

* calculate and convert units in the launcher ([#122](https://github.com/koki-develop/hako/issues/122)) ([b4204ad](https://github.com/koki-develop/hako/commit/b4204ad939c334483863a528002d31d22a02e024))
* give apps a hotkey that brings them to the front ([#117](https://github.com/koki-develop/hako/issues/117)) ([3480967](https://github.com/koki-develop/hako/commit/348096776770fa79aced6fb17e31e7fa47c22af7))
* give the items of Hako in the launcher short names ([#121](https://github.com/koki-develop/hako/issues/121)) ([91872eb](https://github.com/koki-develop/hako/commit/91872eb4fc17edd32695ef615e7e80fb1a0ffc77))

## [0.6.0](https://github.com/koki-develop/hako/compare/v0.5.0...v0.6.0) (2026-12-23)


### Features

* open the settings of macOS from the launcher ([#101](https://github.com/koki-develop/hako/issues/101)) ([39ee864](https://github.com/koki-develop/hako/commit/39ee8645080d609719225f4d442aab122c0fd3fd))
* quit an app from the launcher with Command+K ([#97](https://github.com/koki-develop/hako/issues/97)) ([5cceb92](https://github.com/koki-develop/hako/commit/5cceb92294f2a99dc959a3d5fd2599335c68cf9d))


### Bug Fixes

* bring an app that stays after Quit to the front ([#113](https://github.com/koki-develop/hako/issues/113)) ([e882681](https://github.com/koki-develop/hako/commit/e8826811d73620ea0b409e199bcbcecb728fd5cd))
* show the settings and the welcome once their page has drawn ([#111](https://github.com/koki-develop/hako/issues/111)) ([03292ae](https://github.com/koki-develop/hako/commit/03292aeb0cf4d5fb50017c774811b66e7aae6dce))

## [0.5.0](https://github.com/koki-develop/hako/compare/v0.4.0...v0.5.0) (2026-12-23)


### Features

* hand on the log from the launcher ([#102](https://github.com/koki-develop/hako/issues/102)) ([efaa93a](https://github.com/koki-develop/hako/commit/efaa93ad943e8ed2e15b0d2575b858433e67a541))
* say so when the launcher finds nothing ([#99](https://github.com/koki-develop/hako/issues/99)) ([bf4964c](https://github.com/koki-develop/hako/commit/bf4964c47ff288ae60a95b6d3de792047540a9b2))


### Bug Fixes

* open no menu on a right click in the settings and the first start ([#94](https://github.com/koki-develop/hako/issues/94)) ([44cf6ed](https://github.com/koki-develop/hako/commit/44cf6edf5b0a263974de5f0fa0a619e6e19f06ab))
* show the hand over the GitHub link in the settings ([#98](https://github.com/koki-develop/hako/issues/98)) ([b33adfb](https://github.com/koki-develop/hako/commit/b33adfba28acb4f9891a140d4a335e54ba9547fa))

## [0.4.0](https://github.com/koki-develop/hako/compare/v0.3.0...v0.4.0) (2026-12-23)


### Features

* add an encrypted place for the clipboard history ([#82](https://github.com/koki-develop/hako/issues/82)) ([e4c22be](https://github.com/koki-develop/hako/commit/e4c22be6c9774cf665f1019f71155dacceb64180))
* choose the hotkey of the launcher in the settings ([#65](https://github.com/koki-develop/hako/issues/65)) ([c2de8d0](https://github.com/koki-develop/hako/commit/c2de8d029a8b22b37bf1d1c4bbdeab71549eb3a2))
* tell VoiceOver which item the launcher has selected ([#64](https://github.com/koki-develop/hako/issues/64)) ([563553d](https://github.com/koki-develop/hako/commit/563553d546c1811004e39a109bd676231441fc8f))
* welcome the user on the first start ([#86](https://github.com/koki-develop/hako/issues/86)) ([93b36a6](https://github.com/koki-develop/hako/commit/93b36a67ffee1cbe6584817f6b0d4ebad6330552))


### Bug Fixes

* **deps:** update tauri monorepo ([#40](https://github.com/koki-develop/hako/issues/40)) ([3f9d0ef](https://github.com/koki-develop/hako/commit/3f9d0ef187c811c65570eeebc92ba7b8b818f7d8))
* keep the keyboard in the launcher on Tab and ignore right clicks ([#85](https://github.com/koki-develop/hako/issues/85)) ([b238bb2](https://github.com/koki-develop/hako/commit/b238bb25c6eaf02d63b9d0009d47e85c5b9c9431))
* show whether macOS starts Hako at login as macOS has it ([#83](https://github.com/koki-develop/hako/issues/83)) ([c33c1f6](https://github.com/koki-develop/hako/commit/c33c1f6be6889724a6468134af3317667b32c0bd))

## [0.3.0](https://github.com/koki-develop/hako/compare/v0.2.0...v0.3.0) (2026-12-22)


### Features

* add a settings window ([#57](https://github.com/koki-develop/hako/issues/57)) ([f596396](https://github.com/koki-develop/hako/commit/f596396cc22a54c779a97dc6187f8204602d8b20))
* give Hako its own icon ([#58](https://github.com/koki-develop/hako/issues/58)) ([77a54cc](https://github.com/koki-develop/hako/commit/77a54cc3bc0f3dc01271ee5d3b9972576b1cf291))
* move the menu bar icon while Hako updates ([#61](https://github.com/koki-develop/hako/issues/61)) ([d29bf28](https://github.com/koki-develop/hako/commit/d29bf28bdf5f710600d14602fe634be26b608c9f))
* move the selection with the up and down arrows ([#51](https://github.com/koki-develop/hako/issues/51)) ([087fa30](https://github.com/koki-develop/hako/commit/087fa30c23aa8753aaced6f1ff1f95cbdee2ff7a))
* show the launcher without bringing Hako to the front ([#54](https://github.com/koki-develop/hako/issues/54)) ([9593aad](https://github.com/koki-develop/hako/commit/9593aadd810eb615fec0cc24671bf857f2d77c49))
* update Hako by itself while it is not in use ([#60](https://github.com/koki-develop/hako/issues/60)) ([3ec17e6](https://github.com/koki-develop/hako/commit/3ec17e6720937056fad62f2f034eb5ffdffb20bf))
* update Hako from the menu bar ([#56](https://github.com/koki-develop/hako/issues/56)) ([1f32965](https://github.com/koki-develop/hako/commit/1f32965002fd65371421abdd94fb6ff81af4c043))


### Bug Fixes

* keep a list scrolled by hand where it is, and start again from a damaged database ([#46](https://github.com/koki-develop/hako/issues/46)) ([8c23996](https://github.com/koki-develop/hako/commit/8c23996a4fb67ad9d565b47d8645fd4b270c89e2))
* leave Hako itself and hidden apps out of the launcher ([#50](https://github.com/koki-develop/hako/issues/50)) ([bec521c](https://github.com/koki-develop/hako/commit/bec521cbaa21bcdba0b94f59a1daa581944d4401))

## [0.2.0](https://github.com/koki-develop/hako/compare/v0.1.0...v0.2.0) (2026-12-20)


### Features

* list every app with nothing typed, and put the apps opened from Hako first ([#32](https://github.com/koki-develop/hako/issues/32)) ([9c78f04](https://github.com/koki-develop/hako/commit/9c78f047985b056fa3f388fdadc8aa4bb7b0800d))
* open an app with a click on its row, and light the row under the mouse ([#27](https://github.com/koki-develop/hako/issues/27)) ([07fec89](https://github.com/koki-develop/hako/commit/07fec89d3eb06e406e06122bf6b9a59e30af36a8))
* show the launcher on Liquid Glass, readable on any desktop ([#36](https://github.com/koki-develop/hako/issues/36)) ([171c321](https://github.com/koki-develop/hako/commit/171c321e9762f093f522d15d04bfef0c4819840e))


### Bug Fixes

* a lighter glass on macOS 27, and the selected row and the row under the pointer that stand out ([#39](https://github.com/koki-develop/hako/issues/39)) ([f49feeb](https://github.com/koki-develop/hako/commit/f49feeb9e2c5172e71339c25d360d55492c480df))
* draw app icons in the icon style and the appearance the Mac has now ([#33](https://github.com/koki-develop/hako/issues/33)) ([36378dd](https://github.com/koki-develop/hako/commit/36378dd5902dc00d3b2e199d313b22d44fb45fef))
* keep a row's icon until macOS has made the one in a new icon style ([#37](https://github.com/koki-develop/hako/issues/37)) ([0a864c4](https://github.com/koki-develop/hako/commit/0a864c43baa2b5d106c63f089429c461df0b5cf4))
* show the launcher whole the first time after Hako starts ([#42](https://github.com/koki-develop/hako/issues/42)) ([2bb9889](https://github.com/koki-develop/hako/commit/2bb9889f6a12c169bcdeead2ea877178dd97c16b))
* wait up to three seconds for the icons before the launcher first shows ([#44](https://github.com/koki-develop/hako/issues/44)) ([a87d414](https://github.com/koki-develop/hako/commit/a87d41474300ace3c087aae3244b8933e25fe7a5))

## 0.1.0 (2026-12-19)


### Features

* add a hello world app and build it for macOS in CI ([#1](https://github.com/koki-develop/hako/issues/1)) ([006d201](https://github.com/koki-develop/hako/commit/006d2012a123eddbca331215a1583f35ba6a0529))
* find and open apps from the launcher ([#7](https://github.com/koki-develop/hako/issues/7)) ([dbaae3b](https://github.com/koki-develop/hako/commit/dbaae3ba4e4a94a8db0b68fdaa0d6e3e49025fff))
* keep a record of what Hako did and what failed ([#17](https://github.com/koki-develop/hako/issues/17)) ([d5f8492](https://github.com/koki-develop/hako/commit/d5f84928fecce58881eb74cc9ffa3effc2b76404))
* let the launcher's page load only what it needs ([#21](https://github.com/koki-develop/hako/issues/21)) ([b0ef66f](https://github.com/koki-develop/hako/commit/b0ef66f9d5542dd95ee74676ec4c36b8ff083b1c))
* list every app that matches, in a list that scrolls ([#15](https://github.com/koki-develop/hako/issues/15)) ([016974f](https://github.com/koki-develop/hako/commit/016974f4dfc394aacb976243c0c40bbbd99e997f))
* put the licenses of the libraries Hako is built with in the app ([#14](https://github.com/koki-develop/hako/issues/14)) ([428b095](https://github.com/koki-develop/hako/commit/428b0958e066d879f53bbeeedb77a5be35adf9d7))
* show and hide the launcher with a global hotkey from the menu bar ([#2](https://github.com/koki-develop/hako/issues/2)) ([271d34e](https://github.com/koki-develop/hako/commit/271d34e48e98fc37d5365d2e1846331759fbfcd8))
* show the icon of each app in the launcher ([#13](https://github.com/koki-develop/hako/issues/13)) ([60f7d74](https://github.com/koki-develop/hako/commit/60f7d743e9c219db924052186033f61a5f1b79f9))


### Bug Fixes

* empty the launcher while it is hidden, so it never shows old text ([#18](https://github.com/koki-develop/hako/issues/18)) ([5ff3631](https://github.com/koki-develop/hako/commit/5ff36313de47f354c5aa17a930393a3b40188bca))
* launch apps as apps, so macOS no longer stops Hako from changing them ([#22](https://github.com/koki-develop/hako/issues/22)) ([cce04f4](https://github.com/koki-develop/hako/commit/cce04f4007c654a0e176d96c76593d6de5e7d962))
* refresh an app's icon when the app's folder or Info.plist changes ([#24](https://github.com/koki-develop/hako/issues/24)) ([102a402](https://github.com/koki-develop/hako/commit/102a40242469ceb3aaf19a8823a582309ecd62fc))
* split a query into words at any whitespace, backslash or not ([#10](https://github.com/koki-develop/hako/issues/10)) ([6f4276e](https://github.com/koki-develop/hako/commit/6f4276ec46d5cc073bcda5a8005f2310d255a86f))
