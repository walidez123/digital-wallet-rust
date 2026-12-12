/* ============================================================
   DW Toast — js/components/toast.js
   ------------------------------------------------------------
   Singleton toast notification. The element (.dw-toast) is
   created on first use, so pages need no toast markup.

   USAGE
     DW.toast.show('Saved changes.');
     DW.toast.show('Sent EGP 500 to Ahmed Samy.');

   BEHAVIOR: shows for ~3.2s, resets the timer on repeat calls,
   polite aria-live status. Styles: css/components/feedback.css.
   Requires an #i-check-free inline icon (drawn by this file),
   so no SVG sprite is needed.
   ============================================================ */
(function () {
  'use strict';
  window.DW = window.DW || {};
  var timer = null;

  function ensureToast() {
    var t = document.querySelector('.dw-toast');
    if (!t) {
      t = document.createElement('div');
      t.className = 'dw-toast';
      t.setAttribute('role', 'status');
      t.setAttribute('aria-live', 'polite');
      t.innerHTML =
        '<svg class="dw-ic" viewBox="0 0 24 24" aria-hidden="true"><path d="m4.5 12.5 5 5L19.5 7"/></svg>' +
        '<span class="dw-toast-text"></span>';
      document.body.appendChild(t);
    }
    return t;
  }

  DW.toast = {
    show: function (msg) {
      var t = ensureToast();
      t.querySelector('.dw-toast-text').textContent = msg;
      t.classList.add('show');
      clearTimeout(timer);
      timer = setTimeout(function () { t.classList.remove('show'); }, 3200);
    }
  };
})();
