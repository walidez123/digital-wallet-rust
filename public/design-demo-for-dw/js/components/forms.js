/* ============================================================
   DW Forms — js/components/forms.js
   ------------------------------------------------------------
   Money formatting/parsing helpers, password visibility
   toggles, and OTP code inputs. Validation itself stays in
   your page code — this file supplies the primitives.

   USAGE
     DW.forms.formatMoney(24850.75);            // "EGP 24,850.75"
     DW.forms.formatMoney0(24850.75);           // "EGP 24,851"
     DW.forms.parseAmount('١٢٫٥');               // 12.5 (Arabic-Indic OK)
     DW.forms.validEmail('sara@example.com');   // true

     <div class="dw-pass-wrap">
       <input type="password" id="pw">
       <button type="button" class="dw-pass-toggle" data-pass-target="pw"
               aria-label="Show password" aria-pressed="false">…eye svg…</button>
     </div>

     <div class="dw-otp-row">
       <input class="dw-otp-input" inputmode="numeric" maxlength="1"> ×6
     </div>
     // row dispatches dw:change { detail: { code } } when complete

   AUTO-INIT (DOMContentLoaded): [data-pass-target] toggles and
   every .dw-otp-row. Password toggles swap the <use> href
   between #i-eye and #i-eye-off — include both symbols in your
   SVG sprite. Styles: css/components/forms.css + auth.css.
   ============================================================ */
(function () {
  'use strict';
  window.DW = window.DW || {};

  var ARABIC_DIGITS = '٠١٢٣٤٥٦٧٨٩';
  function parseAmount(raw) {
    var s = String(raw)
      .replace(/[٠-٩]/g, function (ch) { return ARABIC_DIGITS.indexOf(ch); })
      .replace(/٬/g, '').replace(/٫/g, '.').replace(/,/g, '').trim();
    var n = parseFloat(s);
    return isNaN(n) ? NaN : n;
  }
  function formatMoney(n, currency, locale) {
    return new Intl.NumberFormat(locale || 'en-US', {
      style: 'currency', currency: currency || 'EGP',
      maximumFractionDigits: Math.round(n) === n ? 0 : 2
    }).format(n);
  }
  function formatMoney0(n, currency, locale) {
    return new Intl.NumberFormat(locale || 'en-US', {
      style: 'currency', currency: currency || 'EGP', maximumFractionDigits: 0
    }).format(n);
  }
  function validEmail(v) {
    return /^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(String(v).trim());
  }

  function initPassToggles(root) {
    (root || document).querySelectorAll('[data-pass-target]').forEach(function (btn) {
      if (btn.dataset.dwPassInit) return;
      btn.dataset.dwPassInit = '1';
      btn.addEventListener('click', function () {
        var input = document.getElementById(btn.getAttribute('data-pass-target'));
        if (!input) return;
        var show = input.type === 'password';
        input.type = show ? 'text' : 'password';
        btn.setAttribute('aria-pressed', show ? 'true' : 'false');
        btn.setAttribute('aria-label', show ? (btn.dataset.hideLabel || 'Hide password') : (btn.dataset.showLabel || 'Show password'));
        var use = btn.querySelector('use');
        if (use) use.setAttribute('href', show ? '#i-eye-off' : '#i-eye');
        input.focus();
      });
    });
  }

  function initOtp(root) {
    (root || document).querySelectorAll('.dw-otp-row').forEach(function (row) {
      if (row.dataset.dwOtpInit) return;
      row.dataset.dwOtpInit = '1';
      var inputs = Array.prototype.slice.call(row.querySelectorAll('.dw-otp-input'));
      function code() { return inputs.map(function (i) { return i.value; }).join(''); }
      function emit() {
        row.dispatchEvent(new CustomEvent('dw:change', { bubbles: true, detail: { code: code() } }));
      }
      inputs.forEach(function (input, idx) {
        input.addEventListener('input', function () {
          input.value = input.value.replace(/\D/g, '').slice(-1);
          if (input.value && idx < inputs.length - 1) inputs[idx + 1].focus();
          emit();
        });
        input.addEventListener('keydown', function (e) {
          if (e.key === 'Backspace' && !input.value && idx > 0) inputs[idx - 1].focus();
        });
        input.addEventListener('paste', function (e) {
          var text = ((e.clipboardData || window.clipboardData).getData('text') || '').replace(/\D/g, '').slice(0, inputs.length);
          if (text.length < 2) return;
          e.preventDefault();
          text.split('').forEach(function (ch, j) { if (inputs[j]) inputs[j].value = ch; });
          inputs[Math.min(text.length, inputs.length - 1)].focus();
          emit();
        });
      });
    });
  }

  DW.forms = {
    parseAmount: parseAmount,
    formatMoney: formatMoney,
    formatMoney0: formatMoney0,
    validEmail: validEmail,
    otpValue: function (row) {
      return Array.prototype.slice.call(row.querySelectorAll('.dw-otp-input'))
        .map(function (i) { return i.value; }).join('');
    },
    clearOtp: function (row) {
      row.querySelectorAll('.dw-otp-input').forEach(function (i) { i.value = ''; });
      var first = row.querySelector('.dw-otp-input');
      if (first) first.focus();
    }
  };

  function autoInit() {
    initPassToggles(document);
    initOtp(document);
  }
  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', autoInit);
  } else {
    autoInit();
  }
})();
