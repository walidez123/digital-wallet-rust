/* ============================================================
   DW Snapshot donut — js/components/donut.js
   ------------------------------------------------------------
   Interactive two-slice donut (wallet balance vs holiday fund):
   hover/focus previews a slice in the center, click pins it,
   click again returns to the total. Slices are keyboard users.

   USAGE (markup contract documented in donut.css)
     <div data-dw-donut data-wallet-value="24850.75" data-fund-value="13600"
          data-currency="EGP" data-locale="en-US" data-total-label="Total assets">
       …svg with .dw-donut-seg--wallet / --fund circles (r=54)… …legend buttons…
     </div>

   API
     DW.donut.init(elOrSelector)          build + wire
     DW.donut.set(el, walletAmt, fundAmt) update values (animates)
   Legend buttons carry data-slice="wallet|fund" and data-label;
   the center label/amount use .dw-donut-center-label / -amount.
   Fund slice color is slate in Midnight dark (see donut.css).
   Auto-initializes all [data-dw-donut] on DOMContentLoaded.
   ============================================================ */
(function () {
  'use strict';
  window.DW = window.DW || {};
  var CIRC = 339.29; /* 2 * pi * 54 (viewBox r=54 contract) */

  function fmtMoney0(n, currency, loc) {
    return new Intl.NumberFormat(loc || 'en-US', {
      style: 'currency', currency: currency || 'EGP', maximumFractionDigits: 0
    }).format(n);
  }
  function fmtMoney(n, currency, loc) {
    return new Intl.NumberFormat(loc || 'en-US', {
      style: 'currency', currency: currency || 'EGP',
      maximumFractionDigits: Math.round(n) === n ? 0 : 2
    }).format(n);
  }

  function initDonut(input) {
    var el = typeof input === 'string' ? document.querySelector(input) : input;
    if (!el || el.dataset.dwDonutInit) return null;
    el.dataset.dwDonutInit = '1';
    var currency = el.getAttribute('data-currency') || 'EGP';
    var loc = el.getAttribute('data-locale') || 'en-US';
    var totalLabel = el.getAttribute('data-total-label') || 'Total';
    var segW = el.querySelector('.dw-donut-seg--wallet');
    var segF = el.querySelector('.dw-donut-seg--fund');
    var centerLabel = el.querySelector('.dw-donut-center-label');
    var centerAmount = el.querySelector('.dw-donut-center-amount');
    var legendBtns = el.querySelectorAll('[data-slice]');
    var state = { selected: null, hover: null };

    function values() {
      return {
        wallet: parseFloat(el.getAttribute('data-wallet-value')) || 0,
        fund: parseFloat(el.getAttribute('data-fund-value')) || 0
      };
    }
    function sliceLabel(key) {
      var btn = el.querySelector('[data-slice="' + key + '"]');
      return (btn && btn.getAttribute('data-label')) || key;
    }
    function render() {
      var v = values();
      var total = v.wallet + v.fund;
      var walletShare = total > 0 ? v.wallet / total : 0;
      var walletLen = walletShare * CIRC;
      var fundLen = CIRC - walletLen;
      segW.style.strokeDasharray = walletLen + ' ' + (CIRC - walletLen);
      segF.style.strokeDasharray = fundLen + ' ' + (CIRC - fundLen);
      segF.setAttribute('transform', 'rotate(' + (-90 + walletShare * 360) + ' 70 70)');
      var tw = segW.querySelector('title'), tf = segF.querySelector('title');
      if (tw) tw.textContent = sliceLabel('wallet') + ': ' + fmtMoney(v.wallet, currency, loc);
      if (tf) tf.textContent = sliceLabel('fund') + ': ' + fmtMoney(v.fund, currency, loc);
      segW.setAttribute('aria-label', sliceLabel('wallet') + ': ' + fmtMoney(v.wallet, currency, loc));
      segF.setAttribute('aria-label', sliceLabel('fund') + ': ' + fmtMoney(v.fund, currency, loc));

      var active = state.hover || state.selected;
      segW.classList.toggle('is-dim', !!active && active !== 'wallet');
      segF.classList.toggle('is-dim', !!active && active !== 'fund');
      segW.classList.toggle('is-selected', active === 'wallet');
      segF.classList.toggle('is-selected', active === 'fund');
      segW.setAttribute('aria-pressed', state.selected === 'wallet' ? 'true' : 'false');
      segF.setAttribute('aria-pressed', state.selected === 'fund' ? 'true' : 'false');
      legendBtns.forEach(function (b) {
        var key = b.getAttribute('data-slice');
        b.classList.toggle('is-active', active === key);
        b.classList.toggle('is-dim', !!active && active !== key);
        b.setAttribute('aria-pressed', state.selected === key ? 'true' : 'false');
      });

      if (!active) {
        centerLabel.textContent = totalLabel;
        centerAmount.textContent = fmtMoney0(total, currency, loc);
      } else {
        var amt = active === 'wallet' ? v.wallet : v.fund;
        var pct = new Intl.NumberFormat(loc, { style: 'percent', maximumFractionDigits: 0 }).format(total > 0 ? amt / total : 0);
        centerLabel.textContent = sliceLabel(active) + ' · ' + pct;
        centerAmount.textContent = fmtMoney0(amt, currency, loc);
      }
    }
    function bind(elx, key, isButton) {
      elx.addEventListener('mouseenter', function () { state.hover = key; render(); });
      elx.addEventListener('mouseleave', function () { state.hover = null; render(); });
      elx.addEventListener('focus', function () { state.hover = key; render(); });
      elx.addEventListener('blur', function () { state.hover = null; render(); });
      elx.addEventListener('click', function () {
        state.selected = state.selected === key ? null : key;
        render();
      });
      if (!isButton) {
        elx.addEventListener('keydown', function (e) {
          if (e.key === 'Enter' || e.key === ' ') {
            e.preventDefault();
            state.selected = state.selected === key ? null : key;
            render();
          }
        });
      }
    }
    bind(segW, 'wallet', false);
    bind(segF, 'fund', false);
    legendBtns.forEach(function (b) { bind(b, b.getAttribute('data-slice'), true); });

    render();
    var api = {
      set: function (wallet, fund) {
        el.setAttribute('data-wallet-value', String(wallet));
        el.setAttribute('data-fund-value', String(fund));
        render();
      }
    };
    el._dwDonutApi = api;
    return api;
  }

  DW.donut = {
    init: initDonut,
    set: function (el, wallet, fund) {
      var target = typeof el === 'string' ? document.querySelector(el) : el;
      if (!target) return;
      var api = target._dwDonutApi || initDonut(target);
      if (api) api.set(wallet, fund);
    }
  };
  function autoInit() {
    document.querySelectorAll('[data-dw-donut]').forEach(initDonut);
  }
  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', autoInit);
  } else {
    autoInit();
  }
})();
