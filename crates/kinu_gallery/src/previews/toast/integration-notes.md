# Toast基本作例

Rust候補だけでcompile/実機は未実行。

BasicToast::new()はopen=false,count=0,ToastActionsを所有。通常Buttonでcountを増やしてopen=trueを保存、Toastのon_open_change(false,reason)を採用する。作例内にtimerやhover/focus/windowInactive処理を実装しない。既定After(5s)は本体に委譲。DismissはToastActions.closeを呼び、本体のcontrolled拒否・停止条件へ従う。

幅360=desktopViewport22.5rem、contentpadding12/gap16、textgap4、title14px/line20/bold、description14px/line20、Dismiss/Create32h/padx12/gap8/lineheight1。Light白紙/oklch14.5%文字枠/offset4黒12%shadow、Dark反転/shadownone。focusoutline2/offset-1。ボタンはflex/items_center/justify_centerとlineheightを明示。Rootはw_fullだけ、枠と色はcontentへ置きclosed空Rootに枠を残さない。

本体は controlled な単一 Toast で、queue、stack、自動位置、swipe は無い。検証アプリではCreateボタンの下に単一contentを置く（間隔16、closed時0）。positionは同一とは呼ばない。連続Createは同じ単一通知のtitleを更新し、新しいstack要素の生成ではない。これらの内部範囲情報はUIへ注記しない。

親への登録: previews/mod.rsにpub mod toast;、BasicToast::newをpreview_view("toast-basic",...)へ、max_width360。Anatomyはanatomy::anatomy()をcompile対象へ。sourceはBASIC_SOURCE/ANATOMY_SOURCEの全文。compiledAnatomyに示す静的falseRootは説明用、作例本体はcontrolledcallbackを持つ。
