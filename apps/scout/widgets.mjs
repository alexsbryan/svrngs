// SPDX-License-Identifier: AGPL-3.0-or-later
// Scout's widgets: what a question plainly asks for, read from a service that
// keeps it, not from a model. A widget is one entry here and one drawing in
// page.js; agent.mjs's WIDGETS says what a plan may ask of it. Each asks a
// public service that takes no key, from the lender's computer: that service
// learns the city, the ticker or the currencies, and nothing of who asked.
//
// A flight's status is not here: nothing that keeps it answers without a
// key of its own (README.md, "What it does not do").

/** Where each widget asks; a test points these at stand-ins. */
export const AT = {
  places: 'https://geocoding-api.open-meteo.com',
  weather: 'https://api.open-meteo.com',
  prices: 'https://query1.finance.yahoo.com',
  rates: 'https://api.frankfurter.dev',
};

// WMO weather codes, as Open-Meteo gives them, in a person's words.
const SKY = [
  [0, 'Clear'],
  [2, 'Partly cloudy'],
  [3, 'Overcast'],
  [48, 'Fog'],
  [57, 'Drizzle'],
  [67, 'Rain'],
  [77, 'Snow'],
  [82, 'Showers'],
  [86, 'Snow showers'],
  [99, 'Thunderstorm'],
];
const sky = (code) => SKY.find(([upTo]) => code <= upTo)?.[1] ?? 'Unknown';

// How finely each range is drawn.
const EVERY = { '1d': '5m', '5d': '30m', '1mo': '1d', '6mo': '1d', '1y': '1wk', '5y': '1mo' };

async function read(url, signal) {
  // Yahoo refuses a request with no browser-like agent.
  const r = await fetch(url, { signal, headers: { 'user-agent': 'Mozilla/5.0 (scout)' } });
  if (!r.ok) throw new Error(`${new URL(url).hostname} answered ${r.status}`);
  return r.json();
}

const kinds = {
  async weather({ place }, at, signal) {
    if (typeof place !== 'string' || !place.trim()) throw new Error('no place was named');
    const q = encodeURIComponent(place.trim().slice(0, 80));
    const spot = (await read(`${at.places}/v1/search?name=${q}&count=1`, signal)).results?.[0];
    if (!spot) throw new Error(`no place called ${place}`);
    const w = await read(
      `${at.weather}/v1/forecast?latitude=${spot.latitude}&longitude=${spot.longitude}` +
        '&current=temperature_2m,weather_code,wind_speed_10m' +
        '&daily=weather_code,temperature_2m_max,temperature_2m_min&forecast_days=5&timezone=auto',
      signal,
    );
    return {
      place: [spot.name, spot.admin1, spot.country].filter(Boolean).join(', '),
      now: {
        temp: w.current.temperature_2m,
        sky: sky(w.current.weather_code),
        wind: w.current.wind_speed_10m,
      },
      units: { temp: w.current_units.temperature_2m, wind: w.current_units.wind_speed_10m },
      days: w.daily.time.map((date, i) => ({
        date,
        sky: sky(w.daily.weather_code[i]),
        high: w.daily.temperature_2m_max[i],
        low: w.daily.temperature_2m_min[i],
      })),
      source: 'open-meteo.com',
    };
  },

  async chart({ symbol, range }, at, signal) {
    if (typeof symbol !== 'string' || !/^[\w.^=-]{1,15}$/.test(symbol))
      throw new Error('no ticker was named');
    const span = Object.hasOwn(EVERY, range) ? range : '1mo';
    const c = (
      await read(
        `${at.prices}/v8/finance/chart/${encodeURIComponent(symbol)}?range=${span}&interval=${EVERY[span]}`,
        signal,
      )
    ).chart?.result?.[0];
    const closes = c?.indicators?.quote?.[0]?.close ?? [];
    const points = (c?.timestamp ?? [])
      .map((t, i) => ({ t: t * 1000, v: closes[i] }))
      .filter((p) => typeof p.v === 'number');
    if (points.length < 2) throw new Error(`no prices for ${symbol}`);
    return {
      symbol: c.meta.symbol,
      name: c.meta.longName ?? c.meta.shortName ?? c.meta.symbol,
      currency: c.meta.currency ?? '',
      price: c.meta.regularMarketPrice ?? points.at(-1).v,
      range: span,
      points,
      source: 'finance.yahoo.com',
    };
  },

  async money({ amount, from, to }, at, signal) {
    const [a, b] = [String(from).toUpperCase(), String(to).toUpperCase()];
    if (![a, b].every((code) => /^[A-Z]{3}$/.test(code))) throw new Error('no currency was named');
    const sum = Number.isFinite(Number(amount)) && Number(amount) > 0 ? Number(amount) : 1;
    const r = await read(`${at.rates}/v1/latest?base=${a}&symbols=${b}`, signal);
    if (typeof r.rates?.[b] !== 'number') throw new Error(`no rate from ${a} to ${b}`);
    return {
      amount: sum,
      from: a,
      to: b,
      result: sum * r.rates[b],
      date: r.date,
      source: 'frankfurter.dev',
    };
  },
};

/** What a plan's `widget` shows: its data, or a throw saying why there is none. */
export async function show(widget, { at = AT, signal } = {}) {
  if (!Object.hasOwn(kinds, widget.kind)) throw new Error(`no widget called ${widget.kind}`);
  return { kind: widget.kind, ...(await kinds[widget.kind](widget, at, signal)) };
}
