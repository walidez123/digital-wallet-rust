/* ============================================================
   DW Segmented — js/components/segmented.js
   ------------------------------------------------------------
   Exclusive aria-pressed behavior for segmented controls.

   USAGE
     <div class="dw-seg" data-dw-segmented role="group" aria-label="Theme">
       <button type="button" data-value="oasis" aria-pressed="false">Oasis</button>
       <button type="button" data-value="midnight" aria-pressed="true">Midnight</button>
     </div>

     group.addEventListener('dw:change', e => applyTheme(e.detail.value));

   BEHAVIOR: clicking a button presses it and unpresses its
   siblings inside the same [data-dw-segmented] container, then
   dispatches a bubbling dw:change CustomEvent carrying
   { detail: { value } } (data-value, else the button's text).
   Auto-initializes on DOMContentLoaded; DW.segmented.init(root)
   re-scans a subtree. Styles: segmented.css.
   ============================================================ */
(function () {
  'use strict';
  window.DW = window.DW || {};

  function init(root) {
    (root || document).querySelectorAll('[data-dw-segmented]').forEach(function (group) {
      if (group.dataset.dwSegmentedInit) return;
      group.dataset.dwSegmentedInit = '1';
      group.querySelectorAll('button').forEach(function (btn) {
        btn.addEventListener('click', function () {
          group.querySelectorAll('button').forEach(function (b) {
            b.setAttribute('aria-pressed', b === btn ? 'true' : 'false');
          });
          group.dispatchEvent(new CustomEvent('dw:change', {
            bubbles: true,
            detail: { value: btn.getAttribute('data-value') || btn.textContent.trim() }
          }));
        });
      });
    });
  }

  DW.segmented = { init: init };
  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', function () { init(document); });
  } else {
    init(document);
  }
})();
