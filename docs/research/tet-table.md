# Tết date table (Mùng 1 Tết 2025-2045)

## Start time

2026-12-13, while implementing `src/seasonal.rs`; recorded here on 2026-12-14.

## Initial purpose

`seasonal::tet_date` needs the Vietnamese lunar new year (Mùng 1 Tết) for the Tết week accessories, lines and apricot branch (§ Phụ kiện & easter egg theo mùa). The crate may not add a lunar-calendar crate, so the dates are a hard-coded table `TET_TABLE`, 2025..=2045. Constraint: the Vietnamese calendar is computed for UTC+7, so it can differ from the Chinese one (UTC+8) by a day.

## Strategy

Look up each year on Vietnamese lunar-calendar sites and news sources, cross-check at least two per year, and record the years where Vietnam and China differ.

## Checklist

1. Collected Mùng 1 Tết for 2025..=2045 from ngaydep.com, xemlicham.com, thuvienphapluat.vn, vtcnews.vn, baolamdong.vn and vietnameseluxurytravel.com.
2. Compared the Vietnamese dates with the Chinese new year for the same years.
3. Re-confirmed the one divergent year (2030) in a second pass.
4. Encoded the table in `src/seasonal.rs` with the plausibility test `tet_table_is_plausible_lunar_data`.

## Result

| Year | Mùng 1 Tết | Year | Mùng 1 Tết | Year | Mùng 1 Tết |
|---|---|---|---|---|---|
| 2025 | 01-29 | 2032 | 02-11 | 2039 | 01-24 |
| 2026 | 02-17 | 2033 | 01-31 | 2040 | 02-12 |
| 2027 | 02-06 | 2034 | 02-19 | 2041 | 02-01 |
| 2028 | 01-26 | 2035 | 02-08 | 2042 | 01-22 |
| 2029 | 02-13 | 2036 | 01-28 | 2043 | 02-10 |
| 2030 | 02-02 | 2037 | 02-15 | 2044 | 01-30 |
| 2031 | 01-23 | 2038 | 02-04 | 2045 | 02-17 |

2030 is the year Vietnam and China differ: Vietnam 2030-02-02, China 2030-02-03.

### Verification

- Every year was read from the six sources above on 2026-12-13.
- Vietnam 2030-02-02 was re-confirmed in a second pass on ngaydep.com and xemlicham.com. China 2030-02-03 comes from the first pass only and was not re-checked; nothing in the app depends on it.
- `seasonal::tests::tet_table_is_plausible_lunar_data` checks the mechanical part: every date falls between Jan 21 and Feb 20 and consecutive years are 353-355 or 383-385 days apart (a common or a leap lunar year). It cannot catch every one-day error.
- No independent re-verification beyond the second pass above.

### Corroborating links

- https://ngaydep.com/xem-lich-nam-2030.html
- https://www.xemlicham.com/am-lich/nam/2030

## Decision

Action: the table ships in `src/seasonal.rs` (`TET_TABLE`, `tet_date`); its code comment points here. Outside 2025..=2045 `tet_date` returns `None` and no Tết week is shown, so the table must be extended before 2045.

Cross-references: `docs/arch/architecture.md` § Tuning constants (`TET_WEEK_DAYS_BEFORE/AFTER`).

## Addendum: Rằm tháng tám (Trung Thu) 2025-2045

### Start time

2026-12-16, while implementing `easter::calendar_due` (the `mid_autumn` egg), which reads `seasonal::trung_thu_date`.

### Purpose and strategy

Fill `TRUNG_THU_TABLE` (lunar 15/8, Vietnam UTC+7) for 2025..=2045 without a lunar crate. Three independent checks: the dates computed with the astronomical algorithm of Hồ Ngọc Đức (new moon by Jean Meeus, sun longitude, UTC+7), the Vietnamese listing on xemlicham.com, and the Hong Kong Observatory conversion table for the UTC+8 (China) reading of the same algorithm.

### Result

| Year | Rằm tháng tám | Year | Rằm tháng tám | Year | Rằm tháng tám |
|---|---|---|---|---|---|
| 2025 | 10-06 | 2032 | 09-19 | 2039 | 10-02 |
| 2026 | 09-25 | 2033 | 09-08 | 2040 | 09-20 |
| 2027 | 09-15 | 2034 | 09-26 | 2041 | 09-09 |
| 2028 | 10-03 | 2035 | 09-16 | 2042 | 09-28 |
| 2029 | 09-22 | 2036 | 10-04 | 2043 | 09-17 |
| 2030 | 09-12 | 2037 | 09-24 | 2044 | 10-05 |
| 2031 | 10-01 | 2038 | 09-13 | 2045 | 09-25 |

2034 and 2041 are the years Vietnam and China differ: the new moon of the month falls at about 23:13 and 23:16 on the previous day in UTC+7, so Vietnam is a day earlier (Vietnam 2034-09-26 and 2041-09-09, China 2034-09-27 and 2041-09-10).

### Verification

- The algorithm run with UTC+7 reproduces every Mùng 1 Tết of `TET_TABLE` (21 of 21), which was read from six sites.
- The algorithm run with UTC+8 matches the Hong Kong Observatory table (https://www.hko.gov.hk/en/gts/time/calendar/text/files/T2034e.txt, the same URL with each year from 2025 to 2045) for all 21 years (HKO publishes the UTC+8 reading, and it equals the algorithm run with UTC+8 for every year).
- xemlicham.com lists "15/8 âm ... Tết Trung Thu" for each year (https://www.xemlicham.com/am-lich/nam/2034, same pattern for the other years): 21 of 21 equal the table, including 2034-09-26 and 2041-09-09.
- The closest new moon to local midnight is 41 to 46 minutes (2027, 2034, 2041); the algorithm's error is a few minutes, so no date is within its error.
- `seasonal::tests::trung_thu_table_is_plausible_lunar_data` checks the range of each date, the days after Tết (217..=252: seven months of 29 or 30 days plus 14, and a leap year adds a month) and the 2025, 2034 and 2041 entries.

### Decision

Action: the table ships in `src/seasonal.rs` (`TRUNG_THU_TABLE`, `trung_thu_date`); outside 2025..=2045 `trung_thu_date` returns `None` and the `mid_autumn` egg does not fire, so the table must be extended before 2045.
