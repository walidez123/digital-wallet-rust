/* ============================================================
   DW Skeleton — js/components/skeleton.js
   ------------------------------------------------------------
   Replay shimmer skeleton blocks over real content while a
   page/section loads.

   USAGE
     <div class="dw-skeleton-stage">
       <div class="dw-skeleton-wrap" aria-hidden="true">
         <div class="dw-sk-status"><span class="dw-spinner dw-spinner--lg"></span>Loading…</div>
         <div class="dw-sk dw-sk--card">… .dw-sk-line blocks …</div>
       </div>
       <div class="dw-skeleton-content">…real content…</div>
     </div>

     DW.skeleton.replay(stageEl, 1200);  // show, then restore

   The stage must contain one .dw-skeleton-wrap and one
   .dw-skeleton-content. Styles: feedback.css (flat pulsing blocks).
   ============================================================ */
(function () {
  'use strict';
  window.DW = window.DW || {};

  function replay(stage, ms) {
    if (!stage) return;
    var sk = stage.querySelector('.dw-skeleton-wrap');
    var content = stage.querySelector('.dw-skeleton-content');
    if (!sk || !content) return;
    sk.classList.add('show');
    content.classList.add('is-loading');
    content.classList.remove('is-ready');
    content.setAttribute('aria-busy', 'true');
    setTimeout(function () {
      sk.classList.remove('show');
      content.classList.remove('is-loading');
      content.classList.add('is-ready');
      content.setAttribute('aria-busy', 'false');
    }, ms || 1200);
  }

  DW.skeleton = { replay: replay };
})();
