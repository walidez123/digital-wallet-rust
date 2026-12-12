/* ============================================================
   DW Bar chart — js/components/chart.js
   ------------------------------------------------------------
   Generates bars from data-values and wires the full
   interaction model: hover preview, cursor tooltip, click to
   pin (click again to unpin), keyboard arrows, animated total.

   USAGE
     <div class="dw-chart" data-dw-chart
          data-values="420,260,680,390,910,540,730"
          data-total="#chartTotal" data-total-label="#chartTotalLabel"
          data-total-text="7-day total" data-currency="EGP" data-locale="en-US"
          data-of-week-text="{pct} of week total"></div>
     <strong id="chartTotal">—</strong> <small id="chartTotalLabel"></small>

   API
     DW.chart.init(elOrSelector)   build + wire one chart
     DW.chart.select(el, index)    pin a day programmatically
     DW.chart.reset(el)            back to the sum view
   Auto-initializes all [data-dw-chart] on DOMContentLoaded.
   Dates are the last N days ending today (N = data-values count).
   The tooltip element is created by this file on demand.
   Styles: css/components/charts.css.
   ============================================================ */
(function () {
  'use strict';
  window.DW = window.DW || {};

  function fmtMoney(n, currency, loc) {
    return new Intl.NumberFormat(loc || 'en-US', {
      style: 'currency', currency: currency || 'EGP',
      maximumFractionDigits: Math.round(n) === n ? 0 : 2
    }).format(n);
  }
  function fmtMoney0(n, currency, loc) {
    return new Intl.NumberFormat(loc || 'en-US', {
      style: 'currency', currency: currency || 'EGP', maximumFractionDigits: 0
    }).format(n);
  }

  function initChart(input) {
    var el = typeof input === 'string' ? document.querySelector(input) : input;
    if (!el || el.dataset.dwChartInit) return null;
    el.dataset.dwChartInit = '1';

    var values = (el.getAttribute('data-values') || '').split(',').map(function (v) { return parseFloat(v) || 0; });
    if (!values.length) return null;
    var currency = el.getAttribute('data-currency') || 'EGP';
    var loc = el.getAttribute('data-locale') || 'en-US';
    var totalEl = el.getAttribute('data-total') ? document.querySelector(el.getAttribute('data-total')) : null;
    var labelEl = el.getAttribute('data-total-label') ? document.querySelector(el.getAttribute('data-total-label')) : null;
    var sumLabel = el.getAttribute('data-total-text') || 'Total';
    var ofWeekText = el.getAttribute('data-of-week-text') || '{pct} of total';
    var max = Math.max.apply(null, values) || 1;
    var sum = values.reduce(function (a, b) { return a + b; }, 0);
    var state = { selected: values.length - 1, touched: false, preview: null, shown: 0, frame: null };

    function dayDate(i) {
      var d = new Date();
      d.setDate(d.getDate() - (values.length - 1 - i));
      return d;
    }
    function dayLong(i) {
      return new Intl.DateTimeFormat(loc, { weekday: 'long', day: 'numeric', month: 'short' }).format(dayDate(i));
    }
    function animateTotal(to) {
      if (!totalEl) return;
      if (window.matchMedia('(prefers-reduced-motion: reduce)').matches) {
        state.shown = to;
        totalEl.textContent = fmtMoney(to, currency, loc);
        return;
      }
      cancelAnimationFrame(state.frame);
      var from = state.shown, start = null;
      function step(ts) {
        if (!start) start = ts;
        var p = Math.min(1, (ts - start) / 350);
        var eased = 1 - Math.pow(1 - p, 3);
        totalEl.textContent = fmtMoney(Math.round((from + (to - from) * eased) * 100) / 100, currency, loc);
        if (p < 1) state.frame = requestAnimationFrame(step);
        else state.shown = to;
      }
      state.frame = requestAnimationFrame(step);
    }
    function display() {
      if (!totalEl) return;
      if (state.preview !== null) {
        if (labelEl) labelEl.textContent = dayLong(state.preview) + ' total';
        animateTotal(values[state.preview]);
      } else if (!state.touched) {
        if (labelEl) labelEl.textContent = sumLabel;
        animateTotal(sum);
      } else {
        if (labelEl) labelEl.textContent = dayLong(state.selected) + ' total';
        animateTotal(values[state.selected]);
      }
    }
    function setPreview(i) {
      state.preview = i;
      el.querySelectorAll('.dw-bar-col').forEach(function (c, idx) {
        c.classList.toggle('is-hover', idx === i);
      });
      display();
    }

    /* Tooltip (created once, shared) */
    var tip = document.querySelector('.dw-chart-tooltip');
    if (!tip) {
      tip = document.createElement('div');
      tip.className = 'dw-chart-tooltip is-hidden';
      tip.setAttribute('role', 'tooltip');
      tip.innerHTML = '<strong></strong><span></span>';
      document.body.appendChild(tip);
    }
    function hideTip() { tip.classList.add('is-hidden'); }
    function showTip(i, x, y) {
      tip.querySelector('strong').textContent = dayLong(i);
      var pct = new Intl.NumberFormat(loc, { style: 'percent', maximumFractionDigits: 0 }).format(sum ? values[i] / sum : 0);
      tip.querySelector('span').textContent =
        fmtMoney(values[i], currency, loc) + ' · ' + ofWeekText.split('{pct}').join(pct);
      tip.classList.remove('is-hidden');
      var pad = 14, w = tip.offsetWidth, h = tip.offsetHeight;
      var left = x + pad;
      if (left + w > window.innerWidth - 8) left = x - w - pad;
      var top = y + pad;
      if (top + h > window.innerHeight - 8) top = y - h - pad;
      tip.style.left = left + 'px';
      tip.style.top = top + 'px';
    }

    function render() {
      state.preview = null;
      hideTip();
      el.innerHTML = '';
      values.forEach(function (val, i) {
        var col = document.createElement('button');
        col.type = 'button';
        col.className = 'dw-bar-col' + (i === state.selected ? ' selected' : '');
        col.setAttribute('aria-pressed', i === state.selected ? 'true' : 'false');
        col.setAttribute('aria-label', dayLong(i) + ': ' + fmtMoney(val, currency, loc));
        col.innerHTML =
          '<span class="dw-bar-val">' + fmtMoney0(val, currency, loc) + '</span>' +
          '<span class="dw-bar" style="height:' + Math.max(4, Math.round(val / max * 100)) + '%; animation-delay:' + (i * 60) + 'ms"></span>' +
          '<span class="dw-day">' + new Intl.DateTimeFormat(loc, { weekday: 'short' }).format(dayDate(i)) + '</span>';
        col.addEventListener('click', function () {
          if (state.selected === i && state.touched) {
            state.selected = values.length - 1;
            state.touched = false;
          } else {
            state.selected = i;
            state.touched = true;
          }
          render();
        });
        col.addEventListener('mouseenter', function (e) { setPreview(i); showTip(i, e.clientX, e.clientY); });
        col.addEventListener('mousemove', function (e) { showTip(i, e.clientX, e.clientY); });
        col.addEventListener('mouseleave', function () { setPreview(null); hideTip(); });
        col.addEventListener('focus', function () { setPreview(i); });
        col.addEventListener('blur', function () { setPreview(null); hideTip(); });
        el.appendChild(col);
      });
      display();
    }

    /* Keyboard: arrows/Home/End move between bars (RTL-aware) */
    el.addEventListener('keydown', function (e) {
      if (['ArrowLeft', 'ArrowRight', 'Home', 'End'].indexOf(e.key) === -1) return;
      var cols = Array.prototype.slice.call(el.querySelectorAll('.dw-bar-col'));
      var idx = cols.indexOf(document.activeElement);
      if (idx === -1) return;
      var rtl = document.documentElement.dir === 'rtl';
      var next = idx;
      if (e.key === 'Home') next = 0;
      else if (e.key === 'End') next = cols.length - 1;
      else if ((e.key === 'ArrowRight' && !rtl) || (e.key === 'ArrowLeft' && rtl)) next = Math.min(cols.length - 1, idx + 1);
      else next = Math.max(0, idx - 1);
      e.preventDefault();
      cols[next].focus();
    });

    render();
    return {
      select: function (i) { state.selected = i; state.touched = true; render(); },
      reset: function () { state.selected = values.length - 1; state.touched = false; render(); }
    };
  }

  DW.chart = { init: initChart };
  function autoInit() {
    document.querySelectorAll('[data-dw-chart]').forEach(initChart);
  }
  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', autoInit);
  } else {
    autoInit();
  }
})();
