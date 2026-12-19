# Changelog

## [0.2.0](https://github.com/koki-develop/hako/compare/v0.1.0...v0.2.0) (2026-12-19)


### Features

* list every app with nothing typed, and put the apps opened from Hako first ([#32](https://github.com/koki-develop/hako/issues/32)) ([9c78f04](https://github.com/koki-develop/hako/commit/9c78f047985b056fa3f388fdadc8aa4bb7b0800d))
* open an app with a click on its row, and light the row under the mouse ([#27](https://github.com/koki-develop/hako/issues/27)) ([07fec89](https://github.com/koki-develop/hako/commit/07fec89d3eb06e406e06122bf6b9a59e30af36a8))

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
