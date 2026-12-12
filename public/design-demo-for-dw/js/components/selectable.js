/* ============================================================
   DW Selectable groups — js/components/selectable.js
   ------------------------------------------------------------
   Exclusive selection for card lists and quick-action tiles:
   one item pressed/active at a time.

   USAGE
     <div data-dw-selectable-group>
       <button class="dw-mini-card" data-card="4021" aria-pressed="true">…</button>
       <button class="dw-mini-card" data-card="8890" aria-pressed="false">…</button>
     </div>
     <div class="dw-quick-actions" data-dw-selectable-group>
       <button class="dw-quick-action active" data-value="send" aria-pressed="true">…</button>
     </div>

     group.addEventListener('dw:change', e => previewCard(e.detail.value));

   BEHAVIOR: items are [data-dw-selectable], .dw-mini-card, or
   .dw-quick-action inside the group. Clicking sets aria-pressed
   (and .active) exclusively, then dispatches dw:change with
   { detail: { value } } — data-value wins, then data-card.
   Auto-initializes; DW.selectable.init(root) re-scans a subtree.
   Styles: wallet-card.css / quick-actions.css.
   ============================================================ */
(function () {
  'use strict';
  window.DW = window.DW || {};

  function init(root) {
    (root || document).querySelectorAll('[data-dw-selectable-group]').forEach(function (group) {
      if (group.dataset.dwSelectableInit) return;
      group.dataset.dwSelectableInit = '1';
      var items = group.querySelectorAll('[data-dw-selectable], .dw-mini-card, .dw-quick-action');
      items.forEach(function (item) {
        item.addEventListener('click', function () {
          items.forEach(function (it) {
            var on = it === item;
            it.setAttribute('aria-pressed', on ? 'true' : 'false');
            it.classList.toggle('active', on);
          });
          group.dispatchEvent(new CustomEvent('dw:change', {
            bubbles: true,
            detail: { value: item.getAttribute('data-value') || item.dataset.card || '' }
          }));
        });
      });
    });
  }

  DW.selectable = { init: init };
  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', function () { init(document); });
  } else {
    init(document);
  }
})();
