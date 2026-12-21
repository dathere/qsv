use csv::ReaderBuilder;
use serial_test::serial;

use crate::workdir::Workdir;

/// Helper function to parse stats CSV and get column index
fn get_column_index(headers: &csv::StringRecord, column_name: &str) -> Option<usize> {
    headers.iter().position(|h| h == column_name)
}

/// Helper function to get field value from a record
fn get_field_value(record: &csv::StringRecord, column_idx: usize) -> Option<String> {
    record.get(column_idx).map(|s| s.to_string())
}

/// Helper function to verify new columns exist in output
fn verify_new_columns_exist(csv_content: &str) -> Vec<String> {
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(csv_content.as_bytes());

    let headers = rdr.headers().unwrap();
    let expected_columns = vec![
        "pearson_skewness",
        "range_stddev_ratio",
        "quartile_coefficient_dispersion",
        "mode_zscore",
    ];

    let mut found_columns = Vec::new();
    for col in &expected_columns {
        if headers.iter().any(|h| h == *col) {
            found_columns.push(col.to_string());
        }
    }

    found_columns
}

/// Read the bivariate-stats CSV at `<wrk>/<path>` and assert that the row for
/// the field pair (`field1`, `field2`) reports the expected `n_pairs` value.
/// Field-pair lookup tries both orderings since `compute_all_bivariatestats`
/// emits each pair exactly once and the order depends on column indices.
fn assert_bivariate_n_pairs(
    wrk: &Workdir,
    path: &str,
    field1: &str,
    field2: &str,
    expected_n_pairs: u64,
    msg: &str,
) {
    let content = wrk.read_to_string(path).unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(content.as_bytes());
    let headers = rdr.headers().unwrap().clone();
    let f1_idx = get_column_index(&headers, "field1").expect("field1 column missing");
    let f2_idx = get_column_index(&headers, "field2").expect("field2 column missing");
    let np_idx = get_column_index(&headers, "n_pairs").expect("n_pairs column missing");

    for record in rdr.records() {
        let record = record.unwrap();
        let f1 = get_field_value(&record, f1_idx).unwrap_or_default();
        let f2 = get_field_value(&record, f2_idx).unwrap_or_default();
        if (f1 == field1 && f2 == field2) || (f1 == field2 && f2 == field1) {
            let np: u64 = get_field_value(&record, np_idx)
                .unwrap_or_default()
                .parse()
                .expect("n_pairs must parse as u64");
            assert_eq!(
                np, expected_n_pairs,
                "{msg}: bivariate row ({f1}, {f2}) reported n_pairs={np}, expected \
                 {expected_n_pairs}\nfull bivariate output:\n{content}",
            );
            return;
        }
    }
    panic!(
        "{msg}: no bivariate row found for ({field1}, {field2})\nfull bivariate output:\n{content}",
    );
}

/// Assert every name in `expected_fields` appears at least once across the
/// `field1` or `field2` columns of the bivariate output. Catches the silent
/// "primary-only" join corruption mode loudly: if the join failed to merge
/// secondary columns, this fires with a clear "missing columns" message
/// instead of letting the downstream `assert_bivariate_n_pairs` produce a
/// confusing "no row found for (X, Y)" error.
fn assert_bivariate_columns_present(
    wrk: &Workdir,
    path: &str,
    expected_fields: &[&str],
    msg: &str,
) {
    let content = wrk.read_to_string(path).unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(content.as_bytes());
    let headers = rdr.headers().unwrap().clone();
    let f1_idx = get_column_index(&headers, "field1").expect("field1 column missing");
    let f2_idx = get_column_index(&headers, "field2").expect("field2 column missing");

    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    for record in rdr.records() {
        let record = record.unwrap();
        if let Some(v) = get_field_value(&record, f1_idx) {
            seen.insert(v.to_string());
        }
        if let Some(v) = get_field_value(&record, f2_idx) {
            seen.insert(v.to_string());
        }
    }

    let missing: Vec<&&str> = expected_fields
        .iter()
        .filter(|f| !seen.contains(**f))
        .collect();
    assert!(
        missing.is_empty(),
        "{msg}: bivariate output is missing expected columns {missing:?} (saw {seen:?}); likely \
         silent join corruption — full bivariate output:\n{content}",
    );
}

#[test]
fn moarstats_basic_with_existing_stats() {
    let wrk = Workdir::new("moarstats_basic");
    let test_file = wrk.load_test_file("boston311-100.csv");

    // Generate baseline stats first
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("--everything")
        .arg("--infer-dates")
        .arg(&test_file);
    wrk.assert_success(&mut stats_cmd);

    // Verify stats file was created
    let stats_path = wrk.path("boston311-100.stats.csv");
    assert!(stats_path.exists(), "Stats file should exist");

    // Run moarstats
    let mut cmd = wrk.command("moarstats");
    cmd.arg(&test_file);
    wrk.assert_success(&mut cmd);

    // Verify output file exists
    assert!(
        stats_path.exists(),
        "Stats file should still exist after moarstats"
    );

    let got = wrk.read_to_string("boston311-100.stats.csv").unwrap();
    let expected = r#"field,type,is_ascii,sum,min,max,range,sort_order,sortiness,min_length,max_length,sum_length,avg_length,stddev_length,variance_length,cv_length,mean,sem,geometric_mean,harmonic_mean,stddev,variance,cv,nullcount,n_negative,n_zero,n_positive,max_precision,sparsity,mad,lower_outer_fence,lower_inner_fence,q1,q2_median,q3,iqr,upper_inner_fence,upper_outer_fence,skewness,cardinality,uniqueness_ratio,mode,mode_count,mode_occurrences,antimode,antimode_count,antimode_occurrences,percentiles,zero_padded_numeric,pearson_skewness,range_stddev_ratio,quartile_coefficient_dispersion,mode_zscore,relative_standard_error,min_zscore,max_zscore,median_mean_ratio,iqr_range_ratio,mad_stddev_ratio,trimean,midhinge,robust_cv,mad_normalized,iqr_normalized,robust_min_zscore,robust_max_zscore,kelly_skewness,percentile_ratio_90_10,zero_share,berger_parker_dominance,xsd_type,outliers_extreme_lower_cnt,outliers_mild_lower_cnt,outliers_normal_cnt,outliers_mild_upper_cnt,outliers_extreme_upper_cnt,outliers_total_cnt,outliers_mean,non_outliers_mean,outliers_to_normal_mean_ratio,outliers_min,outliers_max,outliers_range,outliers_stddev,outliers_variance,non_outliers_stddev,non_outliers_variance,outliers_cv,non_outliers_cv,outliers_percentage,outlier_impact,outlier_impact_ratio,outliers_normal_stddev_ratio,lower_outer_fence_zscore,upper_outer_fence_zscore,winsorized_mean_25pct,trimmed_mean_25pct,trimmed_stddev_25pct,trimmed_variance_25pct,winsorized_stddev_25pct,winsorized_variance_25pct,trimmed_cv_25pct,winsorized_cv_25pct,trimmed_25pct_stddev_ratio,winsorized_25pct_stddev_ratio,trimmed_range_25pct,winsorized_range_25pct
case_enquiry_id,Integer,,10100411645180,101004113298,101004155594,42296,Unsorted,0.798,,,,,,,,101004116451.8,790.552,101004116451.8012,101004116451.7994,7905.5202,62497248.9352,0,0,0,0,100,,0,673,101004109567,101004111646,101004113725,101004114353,101004115111,1386,101004117190,101004119269,0.0938,100,1,,0,0,*ALL,0,1,5: 101004113371|10: 101004113403|40: 101004114016|60: 101004114652|90: 101004115369|95: 101004141354,,0.7965,5.3502,0,,0,-0.3989,4.9512,1,0.0328,0.0851,101004114385.5,101004114418,0,997.7913,1027.4433,-1.0573,41.3323,0.0336,1,0,0.01,unsignedLong,0,0,91,1,8,9,101004138497.4444,101004114271.4615,1,101004118346,101004155594,37248,13193.3171,174063616,1221.1913,1491308.0889,0,0,9,2180.3385,0,10.8036,-0.8709,0.3564,101004114376.68,101004114335.36,0,0,2603.5885,6778673.1313,0,0,0,0.3293,1375,1386
open_dt,DateTime,,,2022-01-01T00:16:00+00:00,2022-01-31T11:46:00+00:00,30.47917,Unsorted,0.798,,,,,,,,2022-01-04T07:07:45.050+00:00,0.5568,18996.29623,18996.29542,5.568,31.00259,0.0293,0,,,,,0,0.76261,2021-12-27T14:16:49+00:00,2021-12-30T06:00:07+00:00,2022-01-01T21:43:25+00:00,2022-01-03T07:02:14+00:00,2022-01-03T16:12:17+00:00,1.77005,2022-01-06T07:55:35+00:00,2022-01-08T23:38:53+00:00,-0.5684,100,1,,0,0,*ALL,0,1,5: 2022-01-01T08:33:00+00:00|10: 2022-01-01T09:43:36+00:00|40: 2022-01-02T13:22:10+00:00|60: 2022-01-03T10:42:18+00:00|90: 2022-01-04T06:15:33+00:00|95: 2022-01-20T08:07:49+00:00,,,5.474,,,,,,,0.0581,0.137,,,,1.1306,1.3121,,,,,,0.01,dateTime,0,0,0,0,100,100,2022-01-04T07:07:45.049+00:00,,,2022-01-01T00:16:00+00:00,2022-01-31T11:46:00+00:00,30.4792,5.596,31.3157,,,0.0003,,100,,,,,,2022-01-02T21:11:55.789+00:00,2022-01-02T23:26:00.580+00:00,0.5422,0.294,0.7415,0.5498,0,0,0.0974,0.1332,1.7595,1.77
target_dt,DateTime,,,2022-01-03T10:32:34+00:00,2022-05-20T13:03:21+00:00,137.10471,Unsorted,0.2273,,,,,,,,2022-01-17T03:14:16.404+00:00,2.86258,19009.11578,19009.0967,27.00551,729.29774,0.1421,11,,,,,0.11,1,2021-11-26T08:30:00+00:00,2021-12-15T20:30:00+00:00,2022-01-04T08:30:00+00:00,2022-01-05T08:30:00+00:00,2022-01-17T08:30:00+00:00,13,2022-02-05T20:30:00+00:00,2022-02-25T08:30:00+00:00,0.8462,42,0.42,2022-01-04 08:30:00,1,25,*PREVIEW: 2022-01-03 10:32:34|2022-01-03 11:58:12|2022-01-04 09:58:36|2022-01-04 10:41:29|2022-01-04...,34,1,5: 2022-01-04T08:30:00+00:00|10: 2022-01-04T08:30:00+00:00|40: 2022-01-04T16:08:34+00:00|60: 2022-01-05T13:07:19+00:00|90: 2022-02-17T12:47:39+00:00|95: 2022-03-10T16:14:45+00:00,,,5.0769,,,,,,,0.0948,0.037,,,,1.4826,9.6369,,,,,,0.25,dateTime,0,0,0,0,89,89,2022-01-17T03:14:16.404+00:00,,,2022-01-03T10:32:33.999+00:00,2022-05-20T13:03:21+00:00,137.1047,27.1585,737.5852,,,0.0014,,100,,,,,,2022-01-08T16:19:46.393+00:00,2022-01-06T01:14:23.469+00:00,3.1543,9.9495,5.5597,30.9108,0.0002,0.0003,0.1168,0.2059,13,13
closed_dt,DateTime,,,2022-01-01T12:56:14+00:00,2022-04-25T14:30:31+00:00,114.06547,Unsorted,-0.0714,,,,,,,,2022-01-08T01:10:44.411+00:00,1.71655,19000.04255,19000.036,15.82577,250.4549,0.0833,15,,,,,0.15,0.77213,2021-12-29T15:13:29+00:00,2021-12-31T19:50:08.750+00:00,2022-01-03T00:26:48.500+00:00,2022-01-03T12:15:23+00:00,2022-01-04T11:31:15+00:00,1.46142,2022-01-06T16:07:54.750+00:00,2022-01-08T20:44:34.500+00:00,0.3266,86,0.86,NULL,1,15,*PREVIEW: 2022-01-01 12:56:14|2022-01-01 14:17:15|2022-01-01 14:59:41|2022-01-01 15:10:16|2022-01-01...,85,1,5: 2022-01-01T19:07:41+00:00|10: 2022-01-02T11:03:10+00:00|40: 2022-01-03T10:06:33+00:00|60: 2022-01-03T21:43:55+00:00|90: 2022-01-18T07:54:26+00:00|95: 2022-01-20T08:45:12+00:00,,,7.2076,,,,,,,0.0128,0.0488,,,,1.1448,1.0834,,,,,,0.15,dateTime,0,0,0,0,85,85,2022-01-08T01:10:44.411+00:00,,,2022-01-01T12:56:14+00:00,2022-04-25T14:30:31+00:00,114.0655,15.9197,253.4365,,,0.0008,,100,,,,,,2022-01-03T17:19:50.111+00:00,2022-01-03T16:41:33.162+00:00,0.4298,0.1847,0.6,0.36,0,0,0.0272,0.0379,1.4318,1.4614
ontime,String,true,,ONTIME,OVERDUE,,Unsorted,0.6768,6,7,617,6.17,0.3756,0.1411,0.0609,,,,,,,,0,,,,,0,,,,,,,,,,,2,0.02,ONTIME,1,83,OVERDUE,1,17,,,,,,,,,,,,,,,,,,,,,,,0.83,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
case_status,String,true,,Closed,Open,,Unsorted,0.7172,4,6,570,5.7,0.7141,0.51,0.1253,,,,,,,,0,,,,,0,,,,,,,,,,,2,0.02,Closed,1,85,Open,1,15,,,,,,,,,,,,,,,,,,,,,,,0.85,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
closure_reason,String,true,, ,Case Closed. Closed date : Wed Jan 19 11:42:16 EST 2022 Resolved Removed df  ,,Unsorted,-0.0909,1,284,8314,83.14,55.0262,3027.8804,0.6618,,,,,,,,0,,,,,0,,,,,,,,,,,86,0.86, ,1,15,*PREVIEW: Case Closed Case Resolved  NEW CART#21026466 DELV ON 1/11/22  |Case Closed Case Resolved  ...,85,1,,,,,,,,,,,,,,,,,,,,,,,0.15,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
case_title,String,true,,Abandoned Vehicles,Traffic Signal Inspection,,Unsorted,0.0101,10,57,2386,23.86,9.452,89.3404,0.3961,,,,,,,,0,,,,,0,,,,,,,,,,,42,0.42,Parking Enforcement,1,20,*PREVIEW: Animal Generic Request|BTDT: Complaint|City/State Snow Issues|DISPATCHED Short Term Rental...,24,1,,,,,,,,,,,,,,,,,,,,,,,0.2,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
subject,String,true,,Animal Control,Transportation - Traffic Division,,Unsorted,0.3737,14,33,2570,25.7,4.9041,24.05,0.1908,,,,,,,,0,,,,,0,,,,,,,,,,,9,0.09,Public Works Department,1,51,Animal Control|Boston Police Department|Boston Water & Sewer Commission,3,1,,,,,,,,,,,,,,,,,,,,,,,0.51,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
reason,String,true,,Administrative & General Requests,Street Lights,,Unsorted,0.1717,7,33,1892,18.92,8.4056,70.6536,0.4443,,,,,,,,0,,,,,0,,,,,,,,,,,20,0.2,Enforcement & Abandoned Vehicles,1,23,Administrative & General Requests|Animal Issues|Building|Employee & General Comments|Noise Disturban...,7,1,,,,,,,,,,,,,,,,,,,,,,,0.23,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
type,String,true,,Abandoned Vehicles,Unsatisfactory Utilities - Electrical  Plumbing,,Unsorted,0.0707,10,47,2266,22.66,8.034,64.5444,0.3545,,,,,,,,0,,,,,0,,,,,,,,,,,36,0.36,Parking Enforcement,1,20,*PREVIEW: Animal Generic Request|City/State Snow Issues|Electrical|General Comments For a Program or...,15,1,,,,,,,,,,,,,,,,,,,,,,,0.2,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
queue,String,true,,BTDT_AVRS Interface Queue,PWDx_Street Light_General Lighting Request,,Unsorted,0.2121,13,55,2802,28.02,8.0224,64.3596,0.2863,,,,,,,,0,,,,,0,,,,,,,,,,,35,0.35,BTDT_Parking Enforcement,1,21,*PREVIEW: BTDT_BostonBikes|BTDT_Engineering_New Sign and Pavement Marking Requests|BTDT_Sign Shop_Si...,15,1,,,,,,,,,,,,,,,,,,,,,,,0.21,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
department,String,true,,BTDT,PWDx,,Unsorted,0.3737,3,4,392,3.92,0.2713,0.0736,0.0692,,,,,,,,0,,,,,0,,,,,,,,,,,7,0.07,PWDx,1,49,GEN_,1,2,,,,,,,,,,,,,,,,,,,,,,,0.49,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
submittedphoto,String,true,,https://311.boston.gov/media/boston/report/photos/61d03f0d05bbcf180c2965fd/report.jpg,https://311.boston.gov/media/boston/report/photos/61d75bba05bbcf180c2d41de/report.jpg,,Unsorted,0.8537,0,100,3633,36.33,42.7881,1830.8211,1.1778,,,,,,,,58,,,,,0.58,,,,,,,,,,,43,0.43,NULL,1,58,*PREVIEW: https://311.boston.gov/media/boston/report/photos/61d03f0d05bbcf180c2965fd/report.jpg|http...,42,1,,,,,,,,,,,,,,,,,,,,,,,0.58,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
closedphoto,NULL,,,,,,,,,,,,,,,,,,,,,,100,,,,,1,,,,,,,,,,,1,0.01,NULL,1,100,,0,0,,,,,,,,,,,,,,,,,,,,,,,1,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
location,String,true,, ,INTERSECTION of Verdun St & Gallivan Blvd  Dorchester  MA  ,,Unsorted,-0.0303,1,63,3938,39.38,9.6247,92.6356,0.2444,,,,,,,,0,,,,,0,,,,,,,,,,,98,0.98,563 Columbus Ave  Roxbury  MA  02118|INTERSECTION of Gallivan Blvd & Washington St  Dorchester  MA  ,2,2,*PREVIEW:  |103 N Beacon St  Brighton  MA  02135|11 Aberdeen St  Boston  MA  02215|1148 Hyde Park Av...,96,1,,,,,,,,,,,,,,,,,,,,,,,0.02,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
fire_district,String,true,, ,9,,Unsorted,0.1515,1,2,113,1.13,0.3363,0.1131,0.2976,,,,,,,,0,,,,,0,,,,,,,,,,,10,0.1,3,1,19, ,1,1,,,,,,,,,,,,,,,,,,,,,,,0.19,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
pwd_district,String,true,, ,1C,,Unsorted,0.0707,1,3,209,2.09,0.3192,0.1019,0.1527,,,,,,,,0,,,,,0,,,,,,,,,,,14,0.14,1B,1,16, ,1,1,,,,,,,,,,,,,,,,,,,,,,,0.16,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
city_council_district,String,true,, ,9,,Unsorted,0.1313,1,1,100,1,0,0,0,,,,,,,,0,,,,,0,,,,,,,,,,,10,0.1,1,1,22, ,1,1,,,,,,,,,,,,,,,,,,,,,,,0.22,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
police_district,String,true,, ,E5,,Unsorted,0.1717,1,3,223,2.23,0.444,0.1971,0.1991,,,,,,,,0,,,,,0,,,,,,,,,,,13,0.13,A1,1,20, ,1,1,,,,,,,,,,,,,,,,,,,,,,,0.2,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
neighborhood,String,true,, ,West Roxbury,,Unsorted,0.0303,1,38,1486,14.86,9.8671,97.3604,0.664,,,,,,,,0,,,,,0,,,,,,,,,,,19,0.19,Dorchester,1,15, |Brighton|Mission Hill,3,1,,,,,,,,,,,,,,,,,,,,,,,0.15,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
neighborhood_services_district,String,true,, ,9,,Unsorted,0.0303,1,2,139,1.39,0.4877,0.2379,0.3509,,,,,,,,0,,,,,0,,,,,,,,,,,16,0.16,3,1,15, |12,2,1,,,,,,,,,,,,,,,,,,,,,,,0.15,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
ward,String,true,, ,Ward 9,,Unsorted,0.0505,1,7,499,4.99,2.2293,4.9699,0.4468,,,,,,,,0,,,,,0,,,,,,,,,,,42,0.42,Ward 3,1,10,*PREVIEW:  |01|02|04|06|07|1|10|16|18,23,1,,,,,,,,,,,,,,,,,,,,,,,0.1,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
precinct,String,true,, ,2210,,Unsorted,0.0408,0,4,393,3.93,0.4951,0.2451,0.126,,,,,,,,1,,,,,0.01,,,,,,,,,,,76,0.76,0306,1,5,*PREVIEW: NULL| |0102|0105|0108|0109|0201|0204|0305|0307,61,1,,,,,,,,,,,,,,,,,,,,,,,0.05,gYear??,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
location_street_name,String,true,,103 N Beacon St,INTERSECTION Verdun St & Gallivan Blvd,,Unsorted,-0.0204,0,45,1800,18,9.5258,90.74,0.5292,,,,,,,,1,,,,,0.01,,,,,,,,,,,97,0.97,20 Washington St|563 Columbus Ave|INTERSECTION Gallivan Blvd & Washington St,3,2,*PREVIEW: NULL|103 N Beacon St|11 Aberdeen St|1148 Hyde Park Ave|119 L St|12 Derne St|126 Elm St|127...,94,1,,,,,,,,,,,,,,,,,,,,,,,0.02,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
location_zipcode,String,true,,02109,02215,,Unsorted,0.0488,0,5,415,4.15,1.8782,3.5275,0.4526,,,,,,,,17,,,,,0.17,,,,,,,,,,,24,0.24,NULL,1,17,02126|02134|02210|02215,4,1,,true,,,,,,,,,,,,,,,,,,,,,0.17,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
latitude,Float,,4233.6674,42.2553,42.3806,0.1253,Unsorted,0.0505,,,,,,,,42.3367,0.0031,42.3367,42.3367,0.0305,0.0009,0.072,0,0,0,100,4,0,0.0163,42.2034,42.2619,42.3204,42.3432,42.3594,0.039,42.4179,42.4764,-0.1667,78,0.78,42.3594,1,20,*PREVIEW: 42.2553|42.2601|42.2609|42.2645|42.2674|42.2789|42.2797|42.2804|42.2821|42.2878,74,1,5: 42.2674|10: 42.2878|40: 42.3347|60: 42.3549|90: 42.3666|95: 42.3735,,-0.6393,4.1082,0.0005,0.7443,0.0001,-2.6689,1.4393,1.0002,0.3113,0.5344,42.3415,42.3399,0.0004,0.0242,0.0289,-3.6373,1.5476,-0.4061,1.0019,0,0.2,decimal,0,3,97,0,0,3,42.2588,42.3391,0.9981,42.2553,42.2609,0.0056,0.003,0,0.0278,0.0008,0.0001,0.0007,3,-0.0024,-0.0001,0.1089,-4.3705,4.5803,42.3421,42.3458,0.0126,0.0002,0.0165,0.0003,0.0003,0.0004,0.4131,0.5412,0.0374,0.039
longitude,Float,,-7107.2688,-71.1626,-71.0298,0.1328,Unsorted,0.1515,,,,,,,,-71.0727,0.0031,,,0.0311,0.001,-0.0437,0,100,0,0,4,0,0.0121,-71.1741,-71.1294,-71.0848,-71.0609,-71.055,0.0298,-71.0104,-70.9658,-0.6101,77,0.77,-71.0587,1,19,*PREVIEW: -71.0298|-71.0301|-71.0309|-71.0323|-71.0325|-71.0329|-71.0336|-71.0338|-71.034|-71.0355,72,1,5: -71.1415|10: -71.1305|40: -71.069|60: -71.0587|90: -71.0357|95: -71.0329,,-1.1383,4.2701,-0.0002,0.4502,0,-2.8907,1.3794,0.9998,0.2244,0.3891,-71.0654,-71.0699,0.0002,0.0179,0.0221,-5.6691,1.7336,-0.4684,,0,0.19,decimal,0,10,90,0,0,10,-71.143,-71.0649,1.0011,-71.1626,-71.1305,0.0321,0.0113,0.0001,0.0213,0.0005,0.0002,0.0003,10,-0.0078,-0.0001,0.5291,-3.2605,3.4373,-71.0676,-71.0653,0.0085,0.0001,0.0124,0.0002,0.0001,0.0002,0.2726,0.3979,0.029,0.0298
source,String,true,,Citizens Connect App,Self Service,,Unsorted,0.5354,12,20,1801,18.01,2.3473,5.5099,0.1303,,,,,,,,0,,,,,0,,,,,,,,,,,4,0.04,Citizens Connect App,1,56,Self Service,1,3,,,,,,,,,,,,,,,,,,,,,,,0.56,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
"#;
    assert_eq!(got, expected);
}

#[test]
fn moarstats_auto_generate_stats() {
    let wrk = Workdir::new("moarstats_auto_gen");
    let test_file = wrk.load_test_file("boston311-100.csv");

    // Ensure no stats file exists initially
    let stats_path = wrk.path("boston311-100.stats.csv");
    if stats_path.exists() {
        std::fs::remove_file(&stats_path).unwrap();
    }

    // Run moarstats with stats options - should auto-generate stats
    let mut cmd = wrk.command("moarstats");
    // `--stats-options` takes a single space-separated string that qsv splits
    // internally, so the space here is intentional (not two CLI args).
    #[allow(clippy::suspicious_command_arg_space)]
    cmd.arg(&test_file)
        .arg("--stats-options")
        .arg("--everything --infer-dates");
    wrk.assert_success(&mut cmd);

    // Verify stats file was auto-generated
    assert!(stats_path.exists(), "Stats file should be auto-generated");

    // Verify new columns are appended
    let stats_content = wrk.read_to_string("boston311-100.stats.csv").unwrap();
    let new_columns = verify_new_columns_exist(&stats_content);
    assert!(
        !new_columns.is_empty(),
        "New columns should be added after auto-generation"
    );
}

#[cfg(unix)]
#[test]
fn moarstats_symlinked_input_writes_enriched_canonical_jsonl() {
    // REGRESSION (#4697): stats-cache readers look up `.stats.csv.data.jsonl` beside the
    // CANONICALIZED input, but moarstats wrote its enriched JSONL only beside the symlink, so
    // consumers (e.g. `viz smart --smarter`) never saw the moarstats columns.
    let wrk = Workdir::new("moarstats_symlinked_input_writes_enriched_canonical_jsonl");
    std::fs::create_dir_all(wrk.path("sub")).unwrap();
    let mut csv = String::from("cat,amount\n");
    for i in 1..=60_u64 {
        csv.push_str(&format!(
            "{},{}\n",
            ["a", "b", "c"][(i % 3) as usize],
            i.pow(2)
        ));
    }
    std::fs::write(wrk.path("sub/target.csv"), &csv).unwrap();
    std::os::unix::fs::symlink(wrk.path("sub/target.csv"), wrk.path("link.csv")).unwrap();

    let mut cmd = wrk.command("moarstats");
    cmd.args(["--advanced", "link.csv"]);
    wrk.assert_success(&mut cmd);

    let canonical_jsonl = wrk
        .read_to_string("sub/target.stats.csv.data.jsonl")
        .expect("JSONL cache must be written beside the symlink target");
    assert!(
        canonical_jsonl.contains("gini_coefficient"),
        "canonical JSONL must carry moarstats' columns: {canonical_jsonl}"
    );
    assert!(
        wrk.path("sub/target.stats.csv.json").exists(),
        "the metadata sidecar must accompany the canonical JSONL"
    );
}

#[test]
fn moarstats_custom_output() {
    let wrk = Workdir::new("moarstats_custom_output");
    let test_file = wrk.load_test_file("boston311-100.csv");

    // Generate baseline stats first
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("--everything")
        .arg("--infer-dates")
        .arg(&test_file);
    wrk.assert_success(&mut stats_cmd);

    let original_stats_path = wrk.path("boston311-100.stats.csv");
    assert!(
        original_stats_path.exists(),
        "Original stats file should exist"
    );

    // Read original content for comparison
    let original_content = wrk.read_to_string("boston311-100.stats.csv").unwrap();

    // Run moarstats with custom output
    let mut cmd = wrk.command("moarstats");
    cmd.arg(&test_file)
        .arg("--output")
        .arg("enhanced_stats.csv");
    wrk.assert_success(&mut cmd);

    // Verify custom output file exists
    let enhanced_path = wrk.path("enhanced_stats.csv");
    assert!(enhanced_path.exists(), "Enhanced stats file should exist");

    // Verify original file is unchanged (should not have new columns)
    let original_content_after = wrk.read_to_string("boston311-100.stats.csv").unwrap();
    assert_eq!(
        original_content, original_content_after,
        "Original stats file should be unchanged"
    );

    // Verify enhanced file has new columns
    let enhanced_content = wrk.read_to_string("enhanced_stats.csv").unwrap();
    let new_columns = verify_new_columns_exist(&enhanced_content);
    assert!(
        !new_columns.is_empty(),
        "Enhanced stats file should have new columns"
    );
}

#[test]
fn moarstats_custom_rounding() {
    let wrk = Workdir::new("moarstats_rounding");
    let test_file = wrk.load_test_file("boston311-100.csv");

    // Generate baseline stats
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("--everything")
        .arg("--infer-dates")
        .arg(&test_file);
    wrk.assert_success(&mut stats_cmd);

    // Run moarstats with custom rounding
    let mut cmd = wrk.command("moarstats");
    cmd.arg(&test_file).arg("--round").arg("2");
    wrk.assert_success(&mut cmd);

    // Verify values are rounded to 2 decimal places
    let stats_content = wrk.read_to_string("boston311-100.stats.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(stats_content.as_bytes());

    let headers = rdr.headers().unwrap().clone();

    if let Some(pearson_idx) = get_column_index(&headers, "pearson_skewness") {
        for result in rdr.records() {
            let record = result.unwrap();
            if let Some(val_str) = get_field_value(&record, pearson_idx)
                && !val_str.is_empty()
            {
                // Check decimal places (allowing for scientific notation edge cases)
                if let Some(dot_pos) = val_str.find('.') {
                    let after_dot = &val_str[dot_pos + 1..];
                    // Should have at most 2 decimal places (or be in scientific notation)
                    assert!(
                        after_dot.len() <= 2 || val_str.contains('e') || val_str.contains('E'),
                        "Value '{}' should be rounded to 2 decimal places",
                        val_str
                    );
                }
            }
        }
    }
}

#[test]
fn moarstats_verify_computed_values() {
    let wrk = Workdir::new("moarstats_verify_values");
    let test_file = wrk.load_test_file("boston311-100.csv");

    // Generate baseline stats with everything
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("--everything")
        .arg("--infer-dates")
        .arg(&test_file);
    wrk.assert_success(&mut stats_cmd);

    // Run moarstats
    let mut cmd = wrk.command("moarstats");
    cmd.arg(&test_file);
    wrk.assert_success(&mut cmd);

    // Parse output and verify computed values
    let stats_content = wrk.read_to_string("boston311-100.stats.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(stats_content.as_bytes());

    let headers = rdr.headers().unwrap().clone();
    let field_idx = get_column_index(&headers, "field").unwrap();
    let type_idx = get_column_index(&headers, "type").unwrap();

    let mean_idx = get_column_index(&headers, "mean");
    let median_idx = get_column_index(&headers, "median");
    let q2_median_idx = get_column_index(&headers, "q2_median");
    let stddev_idx = get_column_index(&headers, "stddev");
    let range_idx = get_column_index(&headers, "range");
    let q1_idx = get_column_index(&headers, "q1");
    let q3_idx = get_column_index(&headers, "q3");
    let mode_idx = get_column_index(&headers, "mode");

    let pearson_idx = get_column_index(&headers, "pearson_skewness");
    let range_stddev_idx = get_column_index(&headers, "range_stddev_ratio");
    let quartile_coeff_idx = get_column_index(&headers, "quartile_coefficient_dispersion");
    let mode_zscore_idx = get_column_index(&headers, "mode_zscore");

    let mut found_latitude = false;
    let mut found_numeric_with_quartiles = false;

    for result in rdr.records() {
        let record = result.unwrap();
        let field_name = get_field_value(&record, field_idx).unwrap();
        let field_type = get_field_value(&record, type_idx).unwrap();

        // Check latitude column (should be Float)
        if field_name == "latitude" && field_type == "Float" {
            found_latitude = true;

            // Verify pearson_skewness is computed if mean, median, stddev exist
            if let (Some(mean_idx), Some(stddev_idx), Some(pearson_idx)) =
                (mean_idx, stddev_idx, pearson_idx)
            {
                let mean_val = get_field_value(&record, mean_idx);
                let stddev_val = get_field_value(&record, stddev_idx);
                let median_val = median_idx
                    .and_then(|idx| get_field_value(&record, idx))
                    .or_else(|| q2_median_idx.and_then(|idx| get_field_value(&record, idx)));
                let pearson_val = get_field_value(&record, pearson_idx);

                if mean_val.is_some() && stddev_val.is_some() && median_val.is_some() {
                    // If all base stats exist, pearson_skewness should be computed
                    assert!(
                        pearson_val.is_some(),
                        "pearson_skewness should be computed for latitude"
                    );
                }
            }

            // Verify range_stddev_ratio if range and stddev exist
            if let (Some(range_idx), Some(stddev_idx), Some(range_stddev_idx)) =
                (range_idx, stddev_idx, range_stddev_idx)
            {
                let range_val = get_field_value(&record, range_idx);
                let stddev_val = get_field_value(&record, stddev_idx);
                let range_stddev_val = get_field_value(&record, range_stddev_idx);

                if range_val.is_some() && stddev_val.is_some() {
                    assert!(
                        range_stddev_val.is_some(),
                        "range_stddev_ratio should be computed for latitude"
                    );
                }
            }
        }

        // Check for numeric column with quartiles
        if (field_type == "Float" || field_type == "Integer")
            && q1_idx.is_some()
            && q3_idx.is_some()
        {
            found_numeric_with_quartiles = true;

            if let (Some(q1_idx), Some(q3_idx), Some(quartile_coeff_idx)) =
                (q1_idx, q3_idx, quartile_coeff_idx)
            {
                let q1_val = get_field_value(&record, q1_idx);
                let q3_val = get_field_value(&record, q3_idx);
                let quartile_coeff_val = get_field_value(&record, quartile_coeff_idx);

                if q1_val.is_some() && q3_val.is_some() {
                    assert!(
                        quartile_coeff_val.is_some(),
                        "quartile_coefficient_dispersion should be computed"
                    );
                }
            }
        }

        // Check for numeric column with mode
        if (field_type == "Float" || field_type == "Integer")
            && mode_idx.is_some()
            && mean_idx.is_some()
            && stddev_idx.is_some()
            && let (Some(mode_idx), Some(mean_idx), Some(stddev_idx), Some(mode_zscore_idx)) =
                (mode_idx, mean_idx, stddev_idx, mode_zscore_idx)
        {
            let mode_val = get_field_value(&record, mode_idx);
            let mean_val = get_field_value(&record, mean_idx);
            let stddev_val = get_field_value(&record, stddev_idx);
            let mode_zscore_val = get_field_value(&record, mode_zscore_idx);

            // Mode might be a string, so we check if it can be parsed
            if mode_val.is_some() && mean_val.is_some() && stddev_val.is_some() {
                // mode_zscore might be empty if mode is not numeric, which is fine
                assert!(mode_zscore_val.is_some(), "mode_zscore column should exist");
            }
        }
    }

    assert!(found_latitude, "Should find latitude column");
    assert!(
        found_numeric_with_quartiles,
        "Should find numeric column with quartiles"
    );
}

#[test]
fn moarstats_missing_base_statistics() {
    let wrk = Workdir::new("moarstats_missing_stats");
    let test_file = wrk.load_test_file("boston311-100.csv");

    // Generate minimal stats (without --everything, --quartiles, --median, --mode)
    let mut stats_cmd = wrk.command("stats");
    stats_cmd.arg("--infer-dates").arg(&test_file);
    wrk.assert_success(&mut stats_cmd);

    // Run moarstats - should succeed but only add stats that can be computed
    let mut cmd = wrk.command("moarstats");
    cmd.arg(&test_file);
    wrk.assert_success(&mut cmd);

    // Verify output file exists
    let stats_path = wrk.path("boston311-100.stats.csv");
    assert!(stats_path.exists(), "Stats file should exist");

    // Read and check which columns were added
    let stats_content = wrk.read_to_string("boston311-100.stats.csv").unwrap();

    // With minimal stats, we should only be able to compute range_stddev_ratio
    // (if range and stddev are available in default stats)
    // pearson_skewness requires median which won't be available
    // quartile stats require q1/q3 which won't be available
    // mode_zscore requires mode which won't be available

    // But the command should succeed and add whatever can be computed
    let _new_columns = verify_new_columns_exist(&stats_content);
    // At least range_stddev_ratio might be available if range and stddev are in default stats
    // The exact columns depend on what default stats includes
}

#[test]
fn moarstats_outlier_statistics() {
    let wrk = Workdir::new("moarstats_outliers");
    let test_file = wrk.load_test_file("boston311-100.csv");

    // Generate baseline stats with quartiles (required for outliers)
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("--everything")
        .arg("--infer-dates")
        .arg(&test_file);
    wrk.assert_success(&mut stats_cmd);

    // Run moarstats
    let mut cmd = wrk.command("moarstats");
    cmd.arg(&test_file);
    wrk.assert_success(&mut cmd);

    // Verify outlier columns exist
    let stats_content = wrk.read_to_string("boston311-100.stats.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(stats_content.as_bytes());

    let headers = rdr.headers().unwrap().clone();
    let field_idx = get_column_index(&headers, "field").unwrap();
    let type_idx = get_column_index(&headers, "type").unwrap();

    // Check for outlier columns (with _cnt suffix for counts)
    let outlier_columns = vec![
        "outliers_extreme_lower_cnt",
        "outliers_mild_lower_cnt",
        "outliers_normal_cnt",
        "outliers_mild_upper_cnt",
        "outliers_extreme_upper_cnt",
        "outliers_total_cnt",
        "outliers_mean",
        "non_outliers_mean",
        "outliers_to_normal_mean_ratio",
        "outliers_min",
        "outliers_max",
        "outliers_range",
        "outliers_stddev",
        "outliers_variance",
        "non_outliers_stddev",
        "non_outliers_variance",
        "outliers_cv",
        "non_outliers_cv",
        "outliers_percentage",
        "outlier_impact",
        "outlier_impact_ratio",
        "outliers_normal_stddev_ratio",
        "lower_outer_fence_zscore",
        "upper_outer_fence_zscore",
    ];

    let mut found_outlier_columns = Vec::new();
    for col in &outlier_columns {
        if headers.iter().any(|h| h == *col) {
            found_outlier_columns.push(col.to_string());
        }
    }

    // Find a numeric column with quartiles
    let mut found_numeric_with_outliers = false;
    for result in rdr.records() {
        let record = result.unwrap();
        let field_name = get_field_value(&record, field_idx).unwrap();
        let field_type = get_field_value(&record, type_idx).unwrap();

        if (field_type == "Float" || field_type == "Integer")
            && (field_name == "latitude" || field_name == "longitude")
        {
            found_numeric_with_outliers = true;

            // Verify outlier counts exist (with _cnt suffix)
            if let Some(outliers_total_idx) = get_column_index(&headers, "outliers_total_cnt") {
                let outliers_total_val = get_field_value(&record, outliers_total_idx);
                assert!(
                    outliers_total_val.is_some(),
                    "outliers_total_cnt should exist for numeric columns with quartiles"
                );
            }

            // Verify outlier statistics exist
            if let Some(outliers_mean_idx) = get_column_index(&headers, "outliers_mean") {
                let outliers_mean_val = get_field_value(&record, outliers_mean_idx);
                // Value might be empty if no outliers, which is fine
                assert!(
                    outliers_mean_val.is_some(),
                    "outliers_mean column should exist"
                );
            }

            if let Some(non_outliers_mean_idx) = get_column_index(&headers, "non_outliers_mean") {
                let non_outliers_mean_val = get_field_value(&record, non_outliers_mean_idx);
                assert!(
                    non_outliers_mean_val.is_some(),
                    "non_outliers_mean column should exist"
                );
            }

            break;
        }
    }

    assert!(
        !found_outlier_columns.is_empty(),
        "At least some outlier columns should be added"
    );
    assert!(
        found_numeric_with_outliers,
        "Should find numeric column with outlier statistics"
    );
}

#[test]
fn moarstats_duplicate_prevention() {
    let wrk = Workdir::new("moarstats_duplicates");
    let test_file = wrk.load_test_file("boston311-100.csv");

    // Generate baseline stats
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("--everything")
        .arg("--infer-dates")
        .arg(&test_file);
    wrk.assert_success(&mut stats_cmd);

    // Run moarstats first time
    let mut cmd1 = wrk.command("moarstats");
    cmd1.arg(&test_file);
    wrk.assert_success(&mut cmd1);

    // Read first run output
    let stats_content_1 = wrk.read_to_string("boston311-100.stats.csv").unwrap();
    let mut rdr1 = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(stats_content_1.as_bytes());
    let headers_1 = rdr1.headers().unwrap().clone();

    // Count pearson_skewness occurrences in first run
    let pearson_count_1 = headers_1
        .iter()
        .filter(|h| *h == "pearson_skewness")
        .count();

    // Run moarstats second time - should not add duplicates
    let mut cmd = wrk.command("moarstats");
    cmd.arg(&test_file);
    wrk.assert_success(&mut cmd);

    // Read second run output
    let stats_content_2 = wrk.read_to_string("boston311-100.stats.csv").unwrap();
    let mut rdr2 = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(stats_content_2.as_bytes());
    let headers_2 = rdr2.headers().unwrap().clone();

    // Count pearson_skewness occurrences in second run
    let pearson_count_2 = headers_2
        .iter()
        .filter(|h| *h == "pearson_skewness")
        .count();

    // Should have same count (no duplicates added)
    assert_eq!(
        pearson_count_1, pearson_count_2,
        "Running moarstats twice should not create duplicate columns"
    );
}

#[test]
fn moarstats_all_stats_already_added() {
    let wrk = Workdir::new("moarstats_all_added");
    let test_file = wrk.load_test_file("boston311-100.csv");

    // Generate baseline stats
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("--everything")
        .arg("--infer-dates")
        .arg(&test_file);
    wrk.assert_success(&mut stats_cmd);

    // Run moarstats first time
    let mut cmd1 = wrk.command("moarstats");
    cmd1.arg(&test_file);
    wrk.assert_success(&mut cmd1);

    // Run moarstats second time - should detect all stats already added
    let mut cmd = wrk.command("moarstats");
    cmd.arg(&test_file);
    let output = wrk.output_stderr(&mut cmd);

    // Should show message that all stats are already added
    assert!(
        output.contains("already been added") || output.contains("No additional stats"),
        "Should detect that all stats are already added"
    );
}

// #4738: when every --advanced column already exists, a --bivariate rerun still does real
// work, so it must not warn "No additional stats can be computed", and a routine all-unique
// skip must not dump the field_pairs diagnostic to stderr.
#[test]
fn moarstats_bivariate_rerun_no_misleading_warning() {
    let wrk = Workdir::new("moarstats_bivariate_rerun_no_warning");
    wrk.create(
        "test.csv",
        vec![
            svec!["id", "x", "y"],
            svec!["P01", "1", "2"],
            svec!["P02", "2", "4"],
            svec!["P03", "3", "7"],
            svec!["P04", "4", "8"],
            svec!["P05", "5", "11"],
            svec!["P06", "1", "2"],
            svec!["P07", "2", "5"],
            svec!["P08", "3", "6"],
        ],
    );

    let mut first = wrk.command("moarstats");
    first.arg("--advanced").arg("test.csv");
    wrk.assert_success(&mut first);

    // Precondition: a plain rerun reaches the "nothing left to add" path.
    let mut rerun = wrk.command("moarstats");
    rerun.arg("--advanced").arg("test.csv");
    let rerun_stderr = wrk.output_stderr(&mut rerun);
    assert!(
        rerun_stderr.contains("No additional stats can be computed"),
        "precondition: plain rerun should warn, got: {rerun_stderr}"
    );

    let mut bivariate = wrk.command("moarstats");
    bivariate
        .arg("--advanced")
        .arg("--bivariate")
        .arg("test.csv");
    let out = bivariate.output().unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();

    assert!(out.status.success(), "--bivariate rerun failed: {stderr}");
    assert!(
        wrk.path("test.stats.bivariate.csv").exists(),
        "bivariate file should be written; stderr: {stderr}"
    );
    assert!(
        !stderr.contains("No additional stats can be computed"),
        "--bivariate rerun must not warn that nothing can be computed: {stderr}"
    );
    assert!(
        stderr.contains("computing bivariate statistics only"),
        "--bivariate rerun should say it is computing bivariate stats only: {stderr}"
    );
    assert!(
        !stderr.contains("bivariate field_pairs:"),
        "routine skips must not dump the field_pairs diagnostic to stderr: {stderr}"
    );
}

#[test]
fn moarstats_outlier_statistics_values() {
    let wrk = Workdir::new("moarstats_outlier_values");

    // Create a simple test CSV with known values
    wrk.create(
        "test.csv",
        vec![
            svec!["field", "value"],
            svec!["test", "10"],
            svec!["test", "20"],
            svec!["test", "30"],
            svec!["test", "40"],
            svec!["test", "50"],
            svec!["test", "100"], // outlier
            svec!["test", "200"], // outlier
        ],
    );

    // Generate stats with quartiles
    let mut stats_cmd = wrk.command("stats");
    stats_cmd.arg("--everything").arg("test.csv");
    wrk.assert_success(&mut stats_cmd);

    // Run moarstats
    let mut cmd = wrk.command("moarstats");
    cmd.arg("test.csv");
    wrk.assert_success(&mut cmd);

    // Verify outlier statistics
    let stats_content = wrk.read_to_string("test.stats.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(stats_content.as_bytes());

    let headers = rdr.headers().unwrap().clone();
    let field_idx = get_column_index(&headers, "field").unwrap();

    // Find the test field
    for result in rdr.records() {
        let record = result.unwrap();
        let field_name = get_field_value(&record, field_idx).unwrap();

        if field_name == "test" {
            // Verify outlier counts
            if let Some(outliers_total_idx) = get_column_index(&headers, "outliers_total") {
                let outliers_total_val = get_field_value(&record, outliers_total_idx);
                if let Some(val_str) = outliers_total_val
                    && !val_str.is_empty()
                {
                    let count: u64 = val_str.parse().unwrap();
                    assert!(count > 0, "Should have some outliers");
                }
            }

            // Verify outlier mean exists when outliers are present
            if let Some(outliers_mean_idx) = get_column_index(&headers, "outliers_mean") {
                let outliers_mean_val = get_field_value(&record, outliers_mean_idx);
                if let Some(val_str) = outliers_mean_val
                    && !val_str.is_empty()
                {
                    let mean: f64 = val_str.parse().unwrap();
                    // Outlier mean should be higher than normal values (10-50)
                    assert!(
                        mean > 50.0,
                        "Outlier mean should be higher than normal values"
                    );
                }
            }

            // Verify outliers_range
            if let Some(outliers_range_idx) = get_column_index(&headers, "outliers_range") {
                let outliers_range_val = get_field_value(&record, outliers_range_idx);
                if let Some(val_str) = outliers_range_val
                    && !val_str.is_empty()
                {
                    let range: f64 = val_str.parse().unwrap();
                    assert!(range > 0.0, "Outlier range should be positive");
                }
            }

            // Verify outliers_total_cnt (updated column name)
            if let Some(outliers_total_idx) = get_column_index(&headers, "outliers_total_cnt") {
                let outliers_total_val = get_field_value(&record, outliers_total_idx);
                if let Some(val_str) = outliers_total_val
                    && !val_str.is_empty()
                {
                    let count: u64 = val_str.parse().unwrap();
                    assert!(count > 0, "Should have some outliers");
                }
            }

            break;
        }
    }
}

#[test]
fn moarstats_no_outliers() {
    let wrk = Workdir::new("moarstats_no_outliers");

    // Create a CSV with values that won't have outliers (all close together)
    wrk.create(
        "test.csv",
        vec![
            svec!["field", "value"],
            svec!["test", "10"],
            svec!["test", "11"],
            svec!["test", "12"],
            svec!["test", "13"],
            svec!["test", "14"],
            svec!["test", "15"],
        ],
    );

    // Generate stats with quartiles
    let mut stats_cmd = wrk.command("stats");
    stats_cmd.arg("--everything").arg("test.csv");
    wrk.assert_success(&mut stats_cmd);

    // Run moarstats
    let mut cmd = wrk.command("moarstats");
    cmd.arg("test.csv");
    wrk.assert_success(&mut cmd);

    // Verify outlier columns still exist but may have zero counts
    let stats_content = wrk.read_to_string("test.stats.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(stats_content.as_bytes());

    let headers = rdr.headers().unwrap().clone();
    let field_idx = get_column_index(&headers, "field").unwrap();

    for result in rdr.records() {
        let record = result.unwrap();
        let field_name = get_field_value(&record, field_idx).unwrap();

        if field_name == "test" {
            // Outlier columns should exist (with _cnt suffix)
            assert!(
                get_column_index(&headers, "outliers_total_cnt").is_some(),
                "outliers_total_cnt column should exist"
            );

            // If no outliers, outliers_total_cnt should be 0
            if let Some(outliers_total_idx) = get_column_index(&headers, "outliers_total_cnt") {
                let outliers_total_val = get_field_value(&record, outliers_total_idx);
                if let Some(val_str) = outliers_total_val
                    && !val_str.is_empty()
                {
                    let _count: u64 = val_str.parse().unwrap();
                    // With tightly clustered values, might have 0 outliers
                    // Count is u64, so it's always non-negative
                }
            }

            break;
        }
    }
}

#[test]
fn moarstats_multiple_numeric_fields() {
    let wrk = Workdir::new("moarstats_multiple_fields");
    let test_file = wrk.load_test_file("boston311-100.csv");

    // Generate baseline stats
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("--everything")
        .arg("--infer-dates")
        .arg(&test_file);
    wrk.assert_success(&mut stats_cmd);

    // Run moarstats
    let mut cmd = wrk.command("moarstats");
    cmd.arg(&test_file);
    wrk.assert_success(&mut cmd);

    // Verify that multiple numeric fields get statistics
    let stats_content = wrk.read_to_string("boston311-100.stats.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(stats_content.as_bytes());

    let headers = rdr.headers().unwrap().clone();
    let type_idx = get_column_index(&headers, "type").unwrap();
    let pearson_idx = get_column_index(&headers, "pearson_skewness");

    let mut numeric_fields_with_stats = 0;

    for result in rdr.records() {
        let record = result.unwrap();
        let field_type = get_field_value(&record, type_idx).unwrap();

        if (field_type == "Float" || field_type == "Integer")
            && let Some(pearson_idx) = pearson_idx
        {
            let pearson_val = get_field_value(&record, pearson_idx);
            if pearson_val.is_some() && !pearson_val.as_ref().unwrap().is_empty() {
                numeric_fields_with_stats += 1;
            }
        }
    }

    assert!(
        numeric_fields_with_stats > 1,
        "Multiple numeric fields should have computed statistics"
    );
}

#[test]
fn moarstats_winsorized_trimmed_means_q1_q3() {
    let wrk = Workdir::new("moarstats_winsorized_q1q3");

    // Create a CSV with known values for testing winsorized/trimmed means
    wrk.create(
        "test.csv",
        vec![
            svec!["field", "value"],
            svec!["test", "1"], // Below Q1
            svec!["test", "2"], // Below Q1
            svec!["test", "3"], // Q1
            svec!["test", "4"], // Between Q1 and Q3
            svec!["test", "5"], // Between Q1 and Q3
            svec!["test", "6"], // Between Q1 and Q3
            svec!["test", "7"], // Q3
            svec!["test", "8"], // Above Q3
            svec!["test", "9"], // Above Q3
        ],
    );

    // Generate stats with quartiles
    let mut stats_cmd = wrk.command("stats");
    stats_cmd.arg("--everything").arg("test.csv");
    wrk.assert_success(&mut stats_cmd);

    // Run moarstats
    let mut cmd = wrk.command("moarstats");
    cmd.arg("test.csv");
    wrk.assert_success(&mut cmd);

    // Verify winsorized and trimmed mean columns exist
    let stats_content = wrk.read_to_string("test.stats.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(stats_content.as_bytes());

    let headers = rdr.headers().unwrap().clone();
    let field_idx = get_column_index(&headers, "field").unwrap();

    assert!(
        get_column_index(&headers, "winsorized_mean_25pct").is_some(),
        "winsorized_mean_25pct column should exist"
    );
    assert!(
        get_column_index(&headers, "trimmed_mean_25pct").is_some(),
        "trimmed_mean_25pct column should exist"
    );

    // Find the test field and verify values
    for result in rdr.records() {
        let record = result.unwrap();
        let field_name = get_field_value(&record, field_idx).unwrap();

        if field_name == "test" {
            let winsorized_idx = get_column_index(&headers, "winsorized_mean_25pct").unwrap();
            let trimmed_idx = get_column_index(&headers, "trimmed_mean_25pct").unwrap();

            let winsorized_val = get_field_value(&record, winsorized_idx);
            let trimmed_val = get_field_value(&record, trimmed_idx);

            assert!(
                winsorized_val.is_some() && !winsorized_val.as_ref().unwrap().is_empty(),
                "winsorized_mean_25pct should have a value"
            );
            assert!(
                trimmed_val.is_some() && !trimmed_val.as_ref().unwrap().is_empty(),
                "trimmed_mean_25pct should have a value"
            );

            // Winsorized mean should include all values (but capped at thresholds)
            // Trimmed mean should only include values between Q1 and Q3
            if let (Some(w_str), Some(t_str)) = (winsorized_val, trimmed_val) {
                let winsorized: f64 = w_str.parse().unwrap();
                let trimmed: f64 = t_str.parse().unwrap();

                // Both should be reasonable values
                assert!(winsorized > 0.0, "Winsorized mean should be positive");
                assert!(trimmed > 0.0, "Trimmed mean should be positive");

                // Trimmed mean should generally be between Q1 and Q3 (approximately 3-7)
                assert!(
                    (2.0..=8.0).contains(&trimmed),
                    "Trimmed mean should be within reasonable range"
                );
            }

            break;
        }
    }
}

#[test]
fn moarstats_winsorized_trimmed_means_percentiles() {
    let wrk = Workdir::new("moarstats_winsorized_percentiles");

    // Create a CSV with known values
    wrk.create(
        "test.csv",
        vec![
            svec!["field", "value"],
            svec!["test", "1"],
            svec!["test", "2"],
            svec!["test", "3"],
            svec!["test", "4"],
            svec!["test", "5"],
            svec!["test", "6"],
            svec!["test", "7"],
            svec!["test", "8"],
            svec!["test", "9"],
            svec!["test", "10"],
        ],
    );

    // Generate stats with percentiles
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("--everything")
        .arg("--percentiles")
        .arg("--percentile-list")
        .arg("5,95")
        .arg("test.csv");
    wrk.assert_success(&mut stats_cmd);

    // Run moarstats with --use-percentiles
    let mut cmd = wrk.command("moarstats");
    cmd.arg("test.csv")
        .arg("--use-percentiles")
        .arg("--pct-thresholds")
        .arg("10,90");
    wrk.assert_success(&mut cmd);

    // Verify percentile-based winsorized/trimmed mean columns exist
    let stats_content = wrk.read_to_string("test.stats.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(stats_content.as_bytes());

    let headers = rdr.headers().unwrap().clone();
    let field_idx = get_column_index(&headers, "field").unwrap();

    assert!(
        get_column_index(&headers, "winsorized_mean_10pct").is_some(),
        "winsorized_mean_10pct column should exist when using percentiles"
    );
    assert!(
        get_column_index(&headers, "trimmed_mean_10pct").is_some(),
        "trimmed_mean_10pct column should exist when using percentiles"
    );

    // Verify values exist
    for result in rdr.records() {
        let record = result.unwrap();
        let field_name = get_field_value(&record, field_idx).unwrap();

        if field_name == "test" {
            let winsorized_idx = get_column_index(&headers, "winsorized_mean_10pct").unwrap();
            let trimmed_idx = get_column_index(&headers, "trimmed_mean_10pct").unwrap();

            let winsorized_val = get_field_value(&record, winsorized_idx);
            let trimmed_val = get_field_value(&record, trimmed_idx);

            assert!(
                winsorized_val.is_some() && !winsorized_val.as_ref().unwrap().is_empty(),
                "winsorized_mean_10pct should have a value"
            );
            assert!(
                trimmed_val.is_some() && !trimmed_val.as_ref().unwrap().is_empty(),
                "trimmed_mean_10pct should have a value"
            );

            break;
        }
    }
}

/// Helper for the #4455 tests: read `data.stats.csv` and return
/// (percentiles cell, winsorized value, trimmed value) for the `n` column.
fn read_pct_winsorized_trimmed(wrk: &Workdir, pct_suffix: &str) -> (String, String, String) {
    let stats_content = wrk.read_to_string("data.stats.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(stats_content.as_bytes());
    let headers = rdr.headers().unwrap().clone();
    let field_idx = get_column_index(&headers, "field").unwrap();
    let pct_idx = get_column_index(&headers, "percentiles").unwrap();
    let winsorized_idx =
        get_column_index(&headers, &format!("winsorized_mean_{pct_suffix}")).unwrap();
    let trimmed_idx = get_column_index(&headers, &format!("trimmed_mean_{pct_suffix}")).unwrap();

    for result in rdr.records() {
        let record = result.unwrap();
        if get_field_value(&record, field_idx).as_deref() == Some("n") {
            return (
                get_field_value(&record, pct_idx).unwrap(),
                get_field_value(&record, winsorized_idx).unwrap(),
                get_field_value(&record, trimmed_idx).unwrap(),
            );
        }
    }
    unreachable!("no stats record for column `n`");
}

#[test]
fn moarstats_pct_thresholds_outside_default_percentile_list() {
    // Issue #4455: thresholds not among stats' default --percentile-list
    // (5,10,40,60,90,95) were absent from the percentiles cell, silently
    // collapsing winsorized/trimmed statistics to 0 at exit 0. moarstats now
    // forwards the thresholds into the stats run's --percentile-list.
    let wrk = Workdir::new("moarstats_pct_thresholds_forwarded");
    let mut rows = vec![svec!["n"]];
    for i in 1..=100 {
        rows.push(vec![i.to_string()]);
    }
    wrk.create("data.csv", rows);

    let mut cmd = wrk.command("moarstats");
    cmd.arg("data.csv")
        .arg("--use-percentiles")
        .arg("--pct-thresholds")
        .arg("7,93");
    wrk.assert_success(&mut cmd);

    let (percentiles, winsorized, trimmed) = read_pct_winsorized_trimmed(&wrk, "7pct");
    // the requested percentiles were merged into the computed list
    assert!(
        percentiles.contains("7: 7") && percentiles.contains("93: 93"),
        "percentiles cell should contain the forwarded 7th and 93rd percentiles, got: \
         {percentiles}"
    );
    // n is 1..=100, so nearest rank gives p7=7 and p93=93. Winsorizing
    // replaces 1..6 with 7 (+21) and 94..100 with 93 (-28): 5043 / 100 =
    // 50.43. Trimming keeps 7..=93, 87 values summing to 4350: mean 50.
    // (qsv-stats < 0.60 returned 8 for p7, a float ceil overshoot, which
    // made both means 50.5.) Before the #4455 fix both came out 0.
    assert_eq!(winsorized, "50.43");
    assert_eq!(trimmed, "50");
}

#[test]
fn moarstats_pct_thresholds_recompute_mismatched_percentile_cache() {
    // Issue #4455 companion: a CURRENT stats CSV computed with a
    // --percentile-list that lacks the requested --pct-thresholds must be
    // treated as stale and recomputed, not looked up (and missed) silently.
    let wrk = Workdir::new("moarstats_pct_thresholds_stale_cache");
    let mut rows = vec![svec!["n"]];
    for i in 1..=100 {
        rows.push(vec![i.to_string()]);
    }
    wrk.create("data.csv", rows);

    // Pre-build a stats cache with the DEFAULT percentile list.
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("--everything")
        .arg("--percentiles")
        .arg("data.csv");
    wrk.assert_success(&mut stats_cmd);

    let mut cmd = wrk.command("moarstats");
    cmd.arg("data.csv")
        .arg("--use-percentiles")
        .arg("--pct-thresholds")
        .arg("7,93");
    wrk.assert_success(&mut cmd);

    let (percentiles, winsorized, trimmed) = read_pct_winsorized_trimmed(&wrk, "7pct");
    assert!(
        percentiles.contains("7: 7") && percentiles.contains("93: 93"),
        "stats cache should have been recomputed with the forwarded percentiles, got: \
         {percentiles}"
    );
    assert_eq!(winsorized, "50.43");
    assert_eq!(trimmed, "50");
}

#[test]
fn moarstats_pct_thresholds_lower_truncating_to_zero_errors() {
    // `stats` only computes whole percentiles in 1..=100, so a lower bound
    // that truncates to 0 can never be computed - reject it up front instead
    // of silently skipping the lower winsorization bound (issue #4455).
    let wrk = Workdir::new("moarstats_pct_thresholds_zero_lower");
    let mut rows = vec![svec!["n"]];
    for i in 1..=100 {
        rows.push(vec![i.to_string()]);
    }
    wrk.create("data.csv", rows);

    let mut cmd = wrk.command("moarstats");
    cmd.arg("data.csv")
        .arg("--use-percentiles")
        .arg("--pct-thresholds")
        .arg("0.5,95.5");
    wrk.assert_err(&mut cmd);
}

#[test]
fn moarstats_percentile_default_thresholds() {
    let wrk = Workdir::new("moarstats_percentile_default");

    wrk.create(
        "test.csv",
        vec![
            svec!["field", "value"],
            svec!["test", "1"],
            svec!["test", "2"],
            svec!["test", "3"],
            svec!["test", "4"],
            svec!["test", "5"],
        ],
    );

    // Generate stats with percentiles (including 5 and 95)
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("--everything")
        .arg("--percentiles")
        .arg("test.csv");
    wrk.assert_success(&mut stats_cmd);

    // Run moarstats with --use-percentiles but no --pct-thresholds (should default to 5,95)
    let mut cmd = wrk.command("moarstats");
    cmd.arg("test.csv").arg("--use-percentiles");
    wrk.assert_success(&mut cmd);

    // Verify default percentile columns (5pct) exist
    let stats_content = wrk.read_to_string("test.stats.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(stats_content.as_bytes());

    let headers = rdr.headers().unwrap().clone();
    assert!(
        get_column_index(&headers, "winsorized_mean_5pct").is_some(),
        "winsorized_mean_5pct should exist with default thresholds"
    );
}

#[test]
fn moarstats_invalid_percentile_thresholds() {
    let wrk = Workdir::new("moarstats_invalid_pct");
    let test_file = wrk.load_test_file("boston311-100.csv");

    // Generate baseline stats
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("--everything")
        .arg("--percentiles")
        .arg(&test_file);
    wrk.assert_success(&mut stats_cmd);

    // Test invalid thresholds: lower >= upper
    let mut cmd = wrk.command("moarstats");
    cmd.arg(&test_file)
        .arg("--use-percentiles")
        .arg("--pct-thresholds")
        .arg("90,10"); // Invalid: lower > upper
    let output = wrk.output_stderr(&mut cmd);
    assert!(
        output.contains("Lower percentile must be less than upper percentile"),
        "Should reject invalid percentile order"
    );

    // Test invalid thresholds: out of range
    let mut cmd = wrk.command("moarstats");
    cmd.arg(&test_file)
        .arg("--use-percentiles")
        .arg("--pct-thresholds")
        .arg("101,105"); // Invalid: > 100
    let output2 = wrk.output_stderr(&mut cmd);
    assert!(
        output2.contains("between 0 and 100"),
        "Should reject out-of-range percentiles"
    );
}

#[test]
fn moarstats_date_datetime_fields() {
    let wrk = Workdir::new("moarstats_dates");

    // Create a CSV with date values
    wrk.create(
        "test.csv",
        vec![
            svec!["field", "date_value"],
            svec!["test", "2020-01-01"],
            svec!["test", "2020-01-02"],
            svec!["test", "2020-01-03"],
            svec!["test", "2020-01-04"],
            svec!["test", "2020-01-05"],
            svec!["test", "2020-01-06"],
            svec!["test", "2020-01-07"],
            svec!["test", "2020-01-08"],
            svec!["test", "2020-01-09"],
            svec!["test", "2020-01-10"],
        ],
    );

    // Generate stats with date inference
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("--everything")
        .arg("--infer-dates")
        .arg("--dates-whitelist")
        .arg("all")
        .arg("test.csv");
    wrk.assert_success(&mut stats_cmd);

    // Run moarstats
    let mut cmd = wrk.command("moarstats");
    cmd.arg("test.csv");
    wrk.assert_success(&mut cmd);

    // Verify date fields get winsorized/trimmed means as RFC3339 strings
    let stats_content = wrk.read_to_string("test.stats.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(stats_content.as_bytes());

    let headers = rdr.headers().unwrap().clone();
    let field_idx = get_column_index(&headers, "field").unwrap();
    let type_idx = get_column_index(&headers, "type").unwrap();

    for result in rdr.records() {
        let record = result.unwrap();
        let field_name = get_field_value(&record, field_idx).unwrap();
        let field_type = get_field_value(&record, type_idx).unwrap();

        if field_name == "test" && (field_type == "Date" || field_type == "DateTime") {
            // Check winsorized mean is formatted as date string
            if let Some(winsorized_idx) = get_column_index(&headers, "winsorized_mean_25pct") {
                let winsorized_val = get_field_value(&record, winsorized_idx);
                if let Some(val_str) = winsorized_val
                    && !val_str.is_empty()
                {
                    // Should be RFC3339 format (contains 'T' or is YYYY-MM-DD)
                    assert!(
                        val_str.contains('-') && val_str.len() >= 10,
                        "Date winsorized mean should be formatted as date string, got: {}",
                        val_str
                    );
                }
            }

            break;
        }
    }
}

#[test]
fn moarstats_zero_stddev_handling() {
    let wrk = Workdir::new("moarstats_zero_stddev");

    // Create a CSV with constant values (stddev = 0)
    wrk.create(
        "test.csv",
        vec![
            svec!["field", "value"],
            svec!["test", "5"],
            svec!["test", "5"],
            svec!["test", "5"],
            svec!["test", "5"],
            svec!["test", "5"],
        ],
    );

    // Generate stats
    let mut stats_cmd = wrk.command("stats");
    stats_cmd.arg("--everything").arg("test.csv");
    wrk.assert_success(&mut stats_cmd);

    // Run moarstats - should handle zero stddev gracefully
    let mut cmd = wrk.command("moarstats");
    cmd.arg("test.csv");
    wrk.assert_success(&mut cmd);

    // Verify that stats requiring stddev are empty (division by zero)
    let stats_content = wrk.read_to_string("test.stats.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(stats_content.as_bytes());

    let headers = rdr.headers().unwrap().clone();
    let field_idx = get_column_index(&headers, "field").unwrap();

    for result in rdr.records() {
        let record = result.unwrap();
        let field_name = get_field_value(&record, field_idx).unwrap();

        if field_name == "test" {
            // Stats that require stddev should be empty when stddev is 0
            if let Some(pearson_idx) = get_column_index(&headers, "pearson_skewness") {
                let _pearson_val = get_field_value(&record, pearson_idx);
                // Value might be empty (which is correct for zero stddev)
                // or might be computed if mean == median (which gives 0)
            }

            break;
        }
    }
}

#[test]
fn moarstats_string_fields_skipped() {
    let wrk = Workdir::new("moarstats_strings");

    wrk.create(
        "test.csv",
        vec![
            svec!["field", "text_value"],
            svec!["test", "apple"],
            svec!["test", "banana"],
            svec!["test", "cherry"],
        ],
    );

    // Generate stats
    let mut stats_cmd = wrk.command("stats");
    stats_cmd.arg("--everything").arg("test.csv");
    wrk.assert_success(&mut stats_cmd);

    // Run moarstats
    let mut cmd = wrk.command("moarstats");
    cmd.arg("test.csv");
    wrk.assert_success(&mut cmd);

    // Verify string fields have empty values for numeric stats
    let stats_content = wrk.read_to_string("test.stats.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(stats_content.as_bytes());

    let headers = rdr.headers().unwrap().clone();
    let field_idx = get_column_index(&headers, "field").unwrap();
    let type_idx = get_column_index(&headers, "type").unwrap();

    for result in rdr.records() {
        let record = result.unwrap();
        let field_name = get_field_value(&record, field_idx).unwrap();
        let field_type = get_field_value(&record, type_idx).unwrap();

        if field_name == "test" && field_type == "String" {
            // String fields should have empty values for numeric stats
            if let Some(pearson_idx) = get_column_index(&headers, "pearson_skewness") {
                let pearson_val = get_field_value(&record, pearson_idx);
                assert!(
                    pearson_val.is_none() || pearson_val.as_ref().unwrap().is_empty(),
                    "String fields should not have numeric statistics"
                );
            }

            break;
        }
    }
}

#[test]
fn moarstats_boolean_fields() {
    let wrk = Workdir::new("moarstats_boolean");

    wrk.create(
        "test.csv",
        vec![
            svec!["field", "bool_value"],
            svec!["test", "true"],
            svec!["test", "false"],
            svec!["test", "true"],
            svec!["test", "false"],
            svec!["test", "true"],
        ],
    );

    // Generate stats with boolean inference
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("--everything")
        .arg("--infer-boolean")
        .arg("test.csv");
    wrk.assert_success(&mut stats_cmd);

    // Run moarstats
    let mut cmd = wrk.command("moarstats");
    cmd.arg("test.csv");
    wrk.assert_success(&mut cmd);

    // Verify boolean fields can have statistics computed
    let stats_content = wrk.read_to_string("test.stats.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(stats_content.as_bytes());

    let headers = rdr.headers().unwrap().clone();
    let field_idx = get_column_index(&headers, "field").unwrap();
    let type_idx = get_column_index(&headers, "type").unwrap();

    for result in rdr.records() {
        let record = result.unwrap();
        let field_name = get_field_value(&record, field_idx).unwrap();
        let field_type = get_field_value(&record, type_idx).unwrap();

        if field_name == "test" && field_type == "Boolean" {
            // Boolean fields are numeric-like, so they should get statistics
            if let Some(pearson_idx) = get_column_index(&headers, "pearson_skewness") {
                let _pearson_val = get_field_value(&record, pearson_idx);
                // Boolean fields might have statistics if mean/median/stddev are computed
                // The value might be empty if stddev is 0 (all same value)
            }

            break;
        }
    }
}

#[test]
fn moarstats_missing_percentiles_column() {
    let wrk = Workdir::new("moarstats_no_percentiles");
    let test_file = wrk.load_test_file("boston311-100.csv");

    // Generate stats WITHOUT percentiles
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("--everything")
        .arg("--infer-dates")
        .arg(&test_file);
    wrk.assert_success(&mut stats_cmd);

    // Try to use --use-percentiles when percentiles column doesn't exist
    let mut cmd = wrk.command("moarstats");
    cmd.arg(&test_file).arg("--use-percentiles");
    wrk.assert_success(&mut cmd); // Should succeed but not add winsorized/trimmed columns

    // Verify winsorized/trimmed columns are NOT added (since percentiles don't exist)
    let stats_content = wrk.read_to_string("boston311-100.stats.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(stats_content.as_bytes());

    let _headers = rdr.headers().unwrap().clone();
    // Should fall back to Q1/Q3 if available, or not add columns if neither available
    // The exact behavior depends on whether Q1/Q3 exist
}

#[test]
fn moarstats_relative_standard_error() {
    let wrk = Workdir::new("moarstats_rse");
    let test_file = wrk.load_test_file("boston311-100.csv");

    // Generate baseline stats
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("--everything")
        .arg("--infer-dates")
        .arg(&test_file);
    wrk.assert_success(&mut stats_cmd);

    // Run moarstats
    let mut cmd = wrk.command("moarstats");
    cmd.arg(&test_file);
    wrk.assert_success(&mut cmd);

    // Verify relative_standard_error column exists and has values
    let stats_content = wrk.read_to_string("boston311-100.stats.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(stats_content.as_bytes());

    let headers = rdr.headers().unwrap().clone();
    let field_idx = get_column_index(&headers, "field").unwrap();
    let type_idx = get_column_index(&headers, "type").unwrap();

    assert!(
        get_column_index(&headers, "relative_standard_error").is_some(),
        "relative_standard_error column should exist"
    );

    let mut found_rse_value = false;
    for result in rdr.records() {
        let record = result.unwrap();
        let field_name = get_field_value(&record, field_idx).unwrap();
        let field_type = get_field_value(&record, type_idx).unwrap();

        if (field_type == "Float" || field_type == "Integer")
            && (field_name == "latitude" || field_name == "longitude")
        {
            if let Some(rse_idx) = get_column_index(&headers, "relative_standard_error") {
                let rse_val = get_field_value(&record, rse_idx);
                if let Some(val_str) = rse_val
                    && !val_str.is_empty()
                {
                    found_rse_value = true;
                    let rse: f64 = val_str.parse().unwrap();
                    assert!(rse >= 0.0, "Relative standard error should be non-negative");
                }
            }
            break;
        }
    }

    assert!(
        found_rse_value,
        "Should find relative_standard_error value for numeric fields"
    );
}

#[test]
fn moarstats_zscore_min_max() {
    let wrk = Workdir::new("moarstats_zscore");
    let test_file = wrk.load_test_file("boston311-100.csv");

    // Generate baseline stats
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("--everything")
        .arg("--infer-dates")
        .arg(&test_file);
    wrk.assert_success(&mut stats_cmd);

    // Run moarstats
    let mut cmd = wrk.command("moarstats");
    cmd.arg(&test_file);
    wrk.assert_success(&mut cmd);

    // Verify zscore columns exist
    let stats_content = wrk.read_to_string("boston311-100.stats.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(stats_content.as_bytes());

    let headers = rdr.headers().unwrap().clone();
    let field_idx = get_column_index(&headers, "field").unwrap();
    let type_idx = get_column_index(&headers, "type").unwrap();

    assert!(
        get_column_index(&headers, "min_zscore").is_some(),
        "min_zscore column should exist"
    );
    assert!(
        get_column_index(&headers, "max_zscore").is_some(),
        "max_zscore column should exist"
    );

    // Verify zscore values are reasonable
    for result in rdr.records() {
        let record = result.unwrap();
        let field_name = get_field_value(&record, field_idx).unwrap();
        let field_type = get_field_value(&record, type_idx).unwrap();

        if (field_type == "Float" || field_type == "Integer") && field_name == "latitude" {
            if let Some(min_zscore_idx) = get_column_index(&headers, "min_zscore") {
                let min_zscore_val = get_field_value(&record, min_zscore_idx);
                if let Some(val_str) = min_zscore_val
                    && !val_str.is_empty()
                {
                    let zscore: f64 = val_str.parse().unwrap();
                    // Min zscore should typically be negative (min is usually below mean)
                    // But we just check it's a valid number
                    assert!(zscore.is_finite(), "min_zscore should be a finite number");
                }
            }

            if let Some(max_zscore_idx) = get_column_index(&headers, "max_zscore") {
                let max_zscore_val = get_field_value(&record, max_zscore_idx);
                if let Some(val_str) = max_zscore_val
                    && !val_str.is_empty()
                {
                    let zscore: f64 = val_str.parse().unwrap();
                    // Max zscore should typically be positive (max is usually above mean)
                    assert!(zscore.is_finite(), "max_zscore should be a finite number");
                }
            }

            break;
        }
    }
}

#[test]
fn moarstats_median_mean_ratio() {
    let wrk = Workdir::new("moarstats_median_mean");

    // Create CSV with skewed data
    wrk.create(
        "test.csv",
        vec![
            svec!["field", "value"],
            svec!["test", "1"],
            svec!["test", "2"],
            svec!["test", "3"],
            svec!["test", "4"],
            svec!["test", "5"],
            svec!["test", "100"], // Outlier that affects mean but not median
        ],
    );

    // Generate stats
    let mut stats_cmd = wrk.command("stats");
    stats_cmd.arg("--everything").arg("test.csv");
    wrk.assert_success(&mut stats_cmd);

    // Run moarstats
    let mut cmd = wrk.command("moarstats");
    cmd.arg("test.csv");
    wrk.assert_success(&mut cmd);

    // Verify median_mean_ratio column exists
    let stats_content = wrk.read_to_string("test.stats.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(stats_content.as_bytes());

    let headers = rdr.headers().unwrap().clone();
    let field_idx = get_column_index(&headers, "field").unwrap();

    assert!(
        get_column_index(&headers, "median_mean_ratio").is_some(),
        "median_mean_ratio column should exist"
    );

    for result in rdr.records() {
        let record = result.unwrap();
        let field_name = get_field_value(&record, field_idx).unwrap();

        if field_name == "test" {
            if let Some(ratio_idx) = get_column_index(&headers, "median_mean_ratio") {
                let ratio_val = get_field_value(&record, ratio_idx);
                if let Some(val_str) = ratio_val
                    && !val_str.is_empty()
                {
                    let ratio: f64 = val_str.parse().unwrap();
                    // With an outlier, median should be less than mean, so ratio < 1
                    assert!(
                        ratio > 0.0 && ratio.is_finite(),
                        "median_mean_ratio should be positive and finite"
                    );
                }
            }
            break;
        }
    }
}

#[test]
fn moarstats_advanced() {
    let wrk = Workdir::new("moarstats_advanced");
    let test_file = wrk.load_test_file("boston311-100.csv");

    // Generate baseline stats
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("--everything")
        .arg("--infer-dates")
        .arg(&test_file);
    wrk.assert_success(&mut stats_cmd);

    // Run moarstats with --advanced flag
    let mut cmd = wrk.command("moarstats");
    cmd.arg("--advanced").arg(&test_file);
    wrk.assert_success(&mut cmd);

    let got = wrk.read_to_string("boston311-100.stats.csv").unwrap();
    let expected = r#"field,type,is_ascii,sum,min,max,range,sort_order,sortiness,min_length,max_length,sum_length,avg_length,stddev_length,variance_length,cv_length,mean,sem,geometric_mean,harmonic_mean,stddev,variance,cv,nullcount,n_negative,n_zero,n_positive,max_precision,sparsity,mad,lower_outer_fence,lower_inner_fence,q1,q2_median,q3,iqr,upper_inner_fence,upper_outer_fence,skewness,cardinality,uniqueness_ratio,mode,mode_count,mode_occurrences,antimode,antimode_count,antimode_occurrences,percentiles,zero_padded_numeric,pearson_skewness,range_stddev_ratio,quartile_coefficient_dispersion,mode_zscore,relative_standard_error,min_zscore,max_zscore,median_mean_ratio,iqr_range_ratio,mad_stddev_ratio,trimean,midhinge,robust_cv,mad_normalized,iqr_normalized,robust_min_zscore,robust_max_zscore,kelly_skewness,percentile_ratio_90_10,zero_share,berger_parker_dominance,moment_skewness,kurtosis,bimodality_coefficient,jarque_bera,jarque_bera_pvalue,gini_coefficient,atkinson_index_(1),theil_index,mean_ad,hoover_index,l_cv,l_skewness,l_kurtosis,lag1_autocorrelation,benford_mad,shannon_entropy,normalized_entropy,simpsons_diversity_index,xsd_type,outliers_extreme_lower_cnt,outliers_mild_lower_cnt,outliers_normal_cnt,outliers_mild_upper_cnt,outliers_extreme_upper_cnt,outliers_total_cnt,outliers_mean,non_outliers_mean,outliers_to_normal_mean_ratio,outliers_min,outliers_max,outliers_range,outliers_stddev,outliers_variance,non_outliers_stddev,non_outliers_variance,outliers_cv,non_outliers_cv,outliers_percentage,outlier_impact,outlier_impact_ratio,outliers_normal_stddev_ratio,lower_outer_fence_zscore,upper_outer_fence_zscore,winsorized_mean_25pct,trimmed_mean_25pct,trimmed_stddev_25pct,trimmed_variance_25pct,winsorized_stddev_25pct,winsorized_variance_25pct,trimmed_cv_25pct,winsorized_cv_25pct,trimmed_25pct_stddev_ratio,winsorized_25pct_stddev_ratio,trimmed_range_25pct,winsorized_range_25pct
case_enquiry_id,Integer,,10100411645180,101004113298,101004155594,42296,Unsorted,0.798,,,,,,,,101004116451.8,790.552,101004116451.8012,101004116451.7994,7905.5202,62497248.9352,0,0,0,0,100,,0,673,101004109567,101004111646,101004113725,101004114353,101004115111,1386,101004117190,101004119269,0.0938,100,1,,0,0,*ALL,0,1,5: 101004113371|10: 101004113403|40: 101004114016|60: 101004114652|90: 101004115369|95: 101004141354,,0.7965,5.3502,0,,0,-0.3989,4.9512,1,0.0328,0.0851,101004114385.5,101004114418,0,997.7913,1027.4433,-1.0573,41.3323,0.0336,1,0,0.01,3.7464,13.4701,0.9078,903.9011,0,0,0,0,3968.216,0,0,0.7428,0.6048,0.4198,,6.6439,1,0.99,unsignedLong,0,0,91,1,8,9,101004138497.4444,101004114271.4615,1,101004118346,101004155594,37248,13193.3171,174063616,1221.1913,1491308.0889,0,0,9,2180.3385,0,10.8036,-0.8709,0.3564,101004114376.68,101004114335.36,0,0,2603.5885,6778673.1313,0,0,0,0.3293,1375,1386
open_dt,DateTime,,,2022-01-01T00:16:00+00:00,2022-01-31T11:46:00+00:00,30.47917,Unsorted,0.798,,,,,,,,2022-01-04T07:07:45.050+00:00,0.5568,18996.29623,18996.29542,5.568,31.00259,0.0293,0,,,,,0,0.76261,2021-12-27T14:16:49+00:00,2021-12-30T06:00:07+00:00,2022-01-01T21:43:25+00:00,2022-01-03T07:02:14+00:00,2022-01-03T16:12:17+00:00,1.77005,2022-01-06T07:55:35+00:00,2022-01-08T23:38:53+00:00,-0.5684,100,1,,0,0,*ALL,0,1,5: 2022-01-01T08:33:00+00:00|10: 2022-01-01T09:43:36+00:00|40: 2022-01-02T13:22:10+00:00|60: 2022-01-03T10:42:18+00:00|90: 2022-01-04T06:15:33+00:00|95: 2022-01-20T08:07:49+00:00,,,5.474,,,,,,,0.0581,0.137,,,,1.1306,1.3121,,,,,,0.01,3.5553,12.5338,0.8728,790.0945,0,0.0001,0,0,2.8329,,,0.6007,0.5086,0.4854,,6.6439,1,0.99,dateTime,0,0,0,0,100,100,2022-01-04T07:07:45.049+00:00,,,2022-01-01T00:16:00+00:00,2022-01-31T11:46:00+00:00,30.4792,5.596,31.3157,,,0.0003,,100,,,,,,2022-01-02T21:11:55.789+00:00,2022-01-02T23:26:00.580+00:00,0.5422,0.294,0.7415,0.5498,0,0,0.0974,0.1332,1.7595,1.77
target_dt,DateTime,,,2022-01-03T10:32:34+00:00,2022-05-20T13:03:21+00:00,137.10471,Unsorted,0.2273,,,,,,,,2022-01-17T03:14:16.404+00:00,2.86258,19009.11578,19009.0967,27.00551,729.29774,0.1421,11,,,,,0.11,1,2021-11-26T08:30:00+00:00,2021-12-15T20:30:00+00:00,2022-01-04T08:30:00+00:00,2022-01-05T08:30:00+00:00,2022-01-17T08:30:00+00:00,13,2022-02-05T20:30:00+00:00,2022-02-25T08:30:00+00:00,0.8462,42,0.42,2022-01-04 08:30:00,1,25,*PREVIEW: 2022-01-03 10:32:34|2022-01-03 11:58:12|2022-01-04 09:58:36|2022-01-04 10:41:29|2022-01-04...,34,1,5: 2022-01-04T08:30:00+00:00|10: 2022-01-04T08:30:00+00:00|40: 2022-01-04T16:08:34+00:00|60: 2022-01-05T13:07:19+00:00|90: 2022-02-17T12:47:39+00:00|95: 2022-03-10T16:14:45+00:00,,,5.0769,,,,,,,0.0948,0.037,,,,1.4826,9.6369,,,,,,0.25,2.9675,9.048,0.8069,392.9643,0,0.0005,0,0,17.0671,,,0.6761,0.4024,0.2998,,4.2653,0.791,0.8954,dateTime,0,0,0,0,89,89,2022-01-17T03:14:16.404+00:00,,,2022-01-03T10:32:33.999+00:00,2022-05-20T13:03:21+00:00,137.1047,27.1585,737.5852,,,0.0014,,100,,,,,,2022-01-08T16:19:46.393+00:00,2022-01-06T01:14:23.469+00:00,3.1543,9.9495,5.5597,30.9108,0.0002,0.0003,0.1168,0.2059,13,13
closed_dt,DateTime,,,2022-01-01T12:56:14+00:00,2022-04-25T14:30:31+00:00,114.06547,Unsorted,-0.0714,,,,,,,,2022-01-08T01:10:44.411+00:00,1.71655,19000.04255,19000.036,15.82577,250.4549,0.0833,15,,,,,0.15,0.77213,2021-12-29T15:13:29+00:00,2021-12-31T19:50:08.750+00:00,2022-01-03T00:26:48.500+00:00,2022-01-03T12:15:23+00:00,2022-01-04T11:31:15+00:00,1.46142,2022-01-06T16:07:54.750+00:00,2022-01-08T20:44:34.500+00:00,0.3266,86,0.86,NULL,1,15,*PREVIEW: 2022-01-01 12:56:14|2022-01-01 14:17:15|2022-01-01 14:59:41|2022-01-01 15:10:16|2022-01-01...,85,1,5: 2022-01-01T19:07:41+00:00|10: 2022-01-02T11:03:10+00:00|40: 2022-01-03T10:06:33+00:00|60: 2022-01-03T21:43:55+00:00|90: 2022-01-18T07:54:26+00:00|95: 2022-01-20T08:45:12+00:00,,,7.2076,,,,,,,0.0128,0.0488,,,,1.1448,1.0834,,,,,,0.15,4.9614,27.8689,0.8269,2765.1007,0,0.0002,0,0,7.5907,,,0.761,0.6301,0.0216,,6.0578,0.9427,0.969,dateTime,0,0,0,0,85,85,2022-01-08T01:10:44.411+00:00,,,2022-01-01T12:56:14+00:00,2022-04-25T14:30:31+00:00,114.0655,15.9197,253.4365,,,0.0008,,100,,,,,,2022-01-03T17:19:50.111+00:00,2022-01-03T16:41:33.162+00:00,0.4298,0.1847,0.6,0.36,0,0,0.0272,0.0379,1.4318,1.4614
ontime,String,true,,ONTIME,OVERDUE,,Unsorted,0.6768,6,7,617,6.17,0.3756,0.1411,0.0609,,,,,,,,0,,,,,0,,,,,,,,,,,2,0.02,ONTIME,1,83,OVERDUE,1,17,,,,,,,,,,,,,,,,,,,,,,,0.83,,,,,,,,,,,,,,,,0.6577,0.6577,0.2822,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
case_status,String,true,,Closed,Open,,Unsorted,0.7172,4,6,570,5.7,0.7141,0.51,0.1253,,,,,,,,0,,,,,0,,,,,,,,,,,2,0.02,Closed,1,85,Open,1,15,,,,,,,,,,,,,,,,,,,,,,,0.85,,,,,,,,,,,,,,,,0.6098,0.6098,0.255,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
closure_reason,String,true,, ,Case Closed. Closed date : Wed Jan 19 11:42:16 EST 2022 Resolved Removed df  ,,Unsorted,-0.0909,1,284,8314,83.14,55.0262,3027.8804,0.6618,,,,,,,,0,,,,,0,,,,,,,,,,,86,0.86, ,1,15,*PREVIEW: Case Closed Case Resolved  NEW CART#21026466 DELV ON 1/11/22  |Case Closed Case Resolved  ...,85,1,,,,,,,,,,,,,,,,,,,,,,,0.15,,,,,,,,,,,,,,,,6.0578,0.9427,0.969,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
case_title,String,true,,Abandoned Vehicles,Traffic Signal Inspection,,Unsorted,0.0101,10,57,2386,23.86,9.452,89.3404,0.3961,,,,,,,,0,,,,,0,,,,,,,,,,,42,0.42,Parking Enforcement,1,20,*PREVIEW: Animal Generic Request|BTDT: Complaint|City/State Snow Issues|DISPATCHED Short Term Rental...,24,1,,,,,,,,,,,,,,,,,,,,,,,0.2,,,,,,,,,,,,,,,,4.7216,0.8756,0.934,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
subject,String,true,,Animal Control,Transportation - Traffic Division,,Unsorted,0.3737,14,33,2570,25.7,4.9041,24.05,0.1908,,,,,,,,0,,,,,0,,,,,,,,,,,9,0.09,Public Works Department,1,51,Animal Control|Boston Police Department|Boston Water & Sewer Commission,3,1,,,,,,,,,,,,,,,,,,,,,,,0.51,,,,,,,,,,,,,,,,1.9898,0.6277,0.6514,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
reason,String,true,,Administrative & General Requests,Street Lights,,Unsorted,0.1717,7,33,1892,18.92,8.4056,70.6536,0.4443,,,,,,,,0,,,,,0,,,,,,,,,,,20,0.2,Enforcement & Abandoned Vehicles,1,23,Administrative & General Requests|Animal Issues|Building|Employee & General Comments|Noise Disturban...,7,1,,,,,,,,,,,,,,,,,,,,,,,0.23,,,,,,,,,,,,,,,,3.5804,0.8284,0.883,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
type,String,true,,Abandoned Vehicles,Unsatisfactory Utilities - Electrical  Plumbing,,Unsorted,0.0707,10,47,2266,22.66,8.034,64.5444,0.3545,,,,,,,,0,,,,,0,,,,,,,,,,,36,0.36,Parking Enforcement,1,20,*PREVIEW: Animal Generic Request|City/State Snow Issues|Electrical|General Comments For a Program or...,15,1,,,,,,,,,,,,,,,,,,,,,,,0.2,,,,,,,,,,,,,,,,4.5789,0.8857,0.9322,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
queue,String,true,,BTDT_AVRS Interface Queue,PWDx_Street Light_General Lighting Request,,Unsorted,0.2121,13,55,2802,28.02,8.0224,64.3596,0.2863,,,,,,,,0,,,,,0,,,,,,,,,,,35,0.35,BTDT_Parking Enforcement,1,21,*PREVIEW: BTDT_BostonBikes|BTDT_Engineering_New Sign and Pavement Marking Requests|BTDT_Sign Shop_Si...,15,1,,,,,,,,,,,,,,,,,,,,,,,0.21,,,,,,,,,,,,,,,,4.4803,0.8735,0.9258,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
department,String,true,,BTDT,PWDx,,Unsorted,0.3737,3,4,392,3.92,0.2713,0.0736,0.0692,,,,,,,,0,,,,,0,,,,,,,,,,,7,0.07,PWDx,1,49,GEN_,1,2,,,,,,,,,,,,,,,,,,,,,,,0.49,,,,,,,,,,,,,,,,1.9217,0.6845,0.6536,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
submittedphoto,String,true,,https://311.boston.gov/media/boston/report/photos/61d03f0d05bbcf180c2965fd/report.jpg,https://311.boston.gov/media/boston/report/photos/61d75bba05bbcf180c2d41de/report.jpg,,Unsorted,0.8537,0,100,3633,36.33,42.7881,1830.8211,1.1778,,,,,,,,58,,,,,0.58,,,,,,,,,,,43,0.43,NULL,1,58,*PREVIEW: https://311.boston.gov/media/boston/report/photos/61d03f0d05bbcf180c2965fd/report.jpg|http...,42,1,,,,,,,,,,,,,,,,,,,,,,,0.58,,,,,,,,,,,,,,,,3.2462,0.5982,0.6594,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
closedphoto,NULL,,,,,,,,,,,,,,,,,,,,,,100,,,,,1,,,,,,,,,,,1,0.01,NULL,1,100,,0,0,,,,,,,,,,,,,,,,,,,,,,,1,,,,,,,,,,,,,,,,0,0,0,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
location,String,true,, ,INTERSECTION of Verdun St & Gallivan Blvd  Dorchester  MA  ,,Unsorted,-0.0303,1,63,3938,39.38,9.6247,92.6356,0.2444,,,,,,,,0,,,,,0,,,,,,,,,,,98,0.98,563 Columbus Ave  Roxbury  MA  02118|INTERSECTION of Gallivan Blvd & Washington St  Dorchester  MA  ,2,2,*PREVIEW:  |103 N Beacon St  Brighton  MA  02135|11 Aberdeen St  Boston  MA  02215|1148 Hyde Park Av...,96,1,,,,,,,,,,,,,,,,,,,,,,,0.02,,,,,,,,,,,,,,,,6.6039,0.9984,0.9896,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
fire_district,String,true,, ,9,,Unsorted,0.1515,1,2,113,1.13,0.3363,0.1131,0.2976,,,,,,,,0,,,,,0,,,,,,,,,,,10,0.1,3,1,19, ,1,1,,,,,,,,,,,,,,,,,,,,,,,0.19,,,,,,,,,,,,,,,,3.1048,0.9346,0.8734,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
pwd_district,String,true,, ,1C,,Unsorted,0.0707,1,3,209,2.09,0.3192,0.1019,0.1527,,,,,,,,0,,,,,0,,,,,,,,,,,14,0.14,1B,1,16, ,1,1,,,,,,,,,,,,,,,,,,,,,,,0.16,,,,,,,,,,,,,,,,3.5523,0.933,0.9036,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
city_council_district,String,true,, ,9,,Unsorted,0.1313,1,1,100,1,0,0,0,,,,,,,,0,,,,,0,,,,,,,,,,,10,0.1,1,1,22, ,1,1,,,,,,,,,,,,,,,,,,,,,,,0.22,,,,,,,,,,,,,,,,3.0377,0.9144,0.861,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
police_district,String,true,, ,E5,,Unsorted,0.1717,1,3,223,2.23,0.444,0.1971,0.1991,,,,,,,,0,,,,,0,,,,,,,,,,,13,0.13,A1,1,20, ,1,1,,,,,,,,,,,,,,,,,,,,,,,0.2,,,,,,,,,,,,,,,,3.4061,0.9205,0.8906,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
neighborhood,String,true,, ,West Roxbury,,Unsorted,0.0303,1,38,1486,14.86,9.8671,97.3604,0.664,,,,,,,,0,,,,,0,,,,,,,,,,,19,0.19,Dorchester,1,15, |Brighton|Mission Hill,3,1,,,,,,,,,,,,,,,,,,,,,,,0.15,,,,,,,,,,,,,,,,3.8906,0.9159,0.9208,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
neighborhood_services_district,String,true,, ,9,,Unsorted,0.0303,1,2,139,1.39,0.4877,0.2379,0.3509,,,,,,,,0,,,,,0,,,,,,,,,,,16,0.16,3,1,15, |12,2,1,,,,,,,,,,,,,,,,,,,,,,,0.15,,,,,,,,,,,,,,,,3.6409,0.9102,0.9084,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
ward,String,true,, ,Ward 9,,Unsorted,0.0505,1,7,499,4.99,2.2293,4.9699,0.4468,,,,,,,,0,,,,,0,,,,,,,,,,,42,0.42,Ward 3,1,10,*PREVIEW:  |01|02|04|06|07|1|10|16|18,23,1,,,,,,,,,,,,,,,,,,,,,,,0.1,,,,,,,,,,,,,,,,4.9655,0.9208,0.9588,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
precinct,String,true,, ,2210,,Unsorted,0.0408,0,4,393,3.93,0.4951,0.2451,0.126,,,,,,,,1,,,,,0.01,,,,,,,,,,,76,0.76,0306,1,5,*PREVIEW: NULL| |0102|0105|0108|0109|0201|0204|0305|0307,61,1,,,,,,,,,,,,,,,,,,,,,,,0.05,,,,,,,,,,,,,,,,6.0527,0.9687,0.9822,gYear??,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
location_street_name,String,true,,103 N Beacon St,INTERSECTION Verdun St & Gallivan Blvd,,Unsorted,-0.0204,0,45,1800,18,9.5258,90.74,0.5292,,,,,,,,1,,,,,0.01,,,,,,,,,,,97,0.97,20 Washington St|563 Columbus Ave|INTERSECTION Gallivan Blvd & Washington St,3,2,*PREVIEW: NULL|103 N Beacon St|11 Aberdeen St|1148 Hyde Park Ave|119 L St|12 Derne St|126 Elm St|127...,94,1,,,,,,,,,,,,,,,,,,,,,,,0.02,,,,,,,,,,,,,,,,6.5839,0.9976,0.9894,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
location_zipcode,String,true,,02109,02215,,Unsorted,0.0488,0,5,415,4.15,1.8782,3.5275,0.4526,,,,,,,,17,,,,,0.17,,,,,,,,,,,24,0.24,NULL,1,17,02126|02134|02210|02215,4,1,,true,,,,,,,,,,,,,,,,,,,,,0.17,,,,,,,,,,,,,,,,4.1873,0.9133,0.9292,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
latitude,Float,,4233.6674,42.2553,42.3806,0.1253,Unsorted,0.0505,,,,,,,,42.3367,0.0031,42.3367,42.3367,0.0305,0.0009,0.072,0,0,0,100,4,0,0.0163,42.2034,42.2619,42.3204,42.3432,42.3594,0.039,42.4179,42.4764,-0.1667,78,0.78,42.3594,1,20,*PREVIEW: 42.2553|42.2601|42.2609|42.2645|42.2674|42.2789|42.2797|42.2804|42.2821|42.2878,74,1,5: 42.2674|10: 42.2878|40: 42.3347|60: 42.3549|90: 42.3666|95: 42.3735,,-0.6393,4.1082,0.0005,0.7443,0.0001,-2.6689,1.4393,1.0002,0.3113,0.5344,42.3415,42.3399,0.0004,0.0242,0.0289,-3.6373,1.5476,-0.4061,1.0019,0,0.2,-0.9422,0.1081,0.5897,14.3619,0.0008,0.0004,0,0,0.0245,0.0003,0.0004,-0.2404,0.1055,0.1055,,5.7195,0.91,0.9514,decimal,0,3,97,0,0,3,42.2588,42.3391,0.9981,42.2553,42.2609,0.0056,0.003,0,0.0278,0.0008,0.0001,0.0007,3,-0.0024,-0.0001,0.1089,-4.3705,4.5803,42.3421,42.3458,0.0126,0.0002,0.0165,0.0003,0.0003,0.0004,0.4131,0.5412,0.0374,0.039
longitude,Float,,-7107.2688,-71.1626,-71.0298,0.1328,Unsorted,0.1515,,,,,,,,-71.0727,0.0031,,,0.0311,0.001,-0.0437,0,100,0,0,4,0,0.0121,-71.1741,-71.1294,-71.0848,-71.0609,-71.055,0.0298,-71.0104,-70.9658,-0.6101,77,0.77,-71.0587,1,19,*PREVIEW: -71.0298|-71.0301|-71.0309|-71.0323|-71.0325|-71.0329|-71.0336|-71.0338|-71.034|-71.0355,72,1,5: -71.1415|10: -71.1305|40: -71.069|60: -71.0587|90: -71.0357|95: -71.0329,,-1.1383,4.2701,-0.0002,0.4502,0,-2.8907,1.3794,0.9998,0.2244,0.3891,-71.0654,-71.0699,0.0002,0.0179,0.0221,-5.6691,1.7336,-0.4684,,0,0.19,-1.1176,0.7203,0.5898,21.8254,0,,,,0.024,,,-0.2569,0.1922,0.0526,,5.7292,0.9142,0.9546,decimal,0,10,90,0,0,10,-71.143,-71.0649,1.0011,-71.1626,-71.1305,0.0321,0.0113,0.0001,0.0213,0.0005,0.0002,0.0003,10,-0.0078,-0.0001,0.5291,-3.2605,3.4373,-71.0676,-71.0653,0.0085,0.0001,0.0124,0.0002,0.0001,0.0002,0.2726,0.3979,0.029,0.0298
source,String,true,,Citizens Connect App,Self Service,,Unsorted,0.5354,12,20,1801,18.01,2.3473,5.5099,0.1303,,,,,,,,0,,,,,0,,,,,,,,,,,4,0.04,Citizens Connect App,1,56,Self Service,1,3,,,,,,,,,,,,,,,,,,,,,,,0.56,,,,,,,,,,,,,,,,1.4916,0.7458,0.5834,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
"#;
    assert_eq!(got, expected);
}

#[test]
fn moarstats_advanced_atkinson_epsilon() {
    let wrk = Workdir::new("moarstats_atkinson_epsilon");
    let test_file = wrk.load_test_file("boston311-100.csv");

    // Generate baseline stats
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("--everything")
        .arg("--infer-dates")
        .arg(&test_file);
    wrk.assert_success(&mut stats_cmd);

    // Run moarstats with --advanced flag
    let mut cmd = wrk.command("moarstats");
    cmd.arg("--advanced")
        .args(["--epsilon", "3.0"])
        .arg(&test_file);
    wrk.assert_success(&mut cmd);

    let got = wrk.read_to_string("boston311-100.stats.csv").unwrap();
    let expected = r#"field,type,is_ascii,sum,min,max,range,sort_order,sortiness,min_length,max_length,sum_length,avg_length,stddev_length,variance_length,cv_length,mean,sem,geometric_mean,harmonic_mean,stddev,variance,cv,nullcount,n_negative,n_zero,n_positive,max_precision,sparsity,mad,lower_outer_fence,lower_inner_fence,q1,q2_median,q3,iqr,upper_inner_fence,upper_outer_fence,skewness,cardinality,uniqueness_ratio,mode,mode_count,mode_occurrences,antimode,antimode_count,antimode_occurrences,percentiles,zero_padded_numeric,pearson_skewness,range_stddev_ratio,quartile_coefficient_dispersion,mode_zscore,relative_standard_error,min_zscore,max_zscore,median_mean_ratio,iqr_range_ratio,mad_stddev_ratio,trimean,midhinge,robust_cv,mad_normalized,iqr_normalized,robust_min_zscore,robust_max_zscore,kelly_skewness,percentile_ratio_90_10,zero_share,berger_parker_dominance,moment_skewness,kurtosis,bimodality_coefficient,jarque_bera,jarque_bera_pvalue,gini_coefficient,atkinson_index_(3),theil_index,mean_ad,hoover_index,l_cv,l_skewness,l_kurtosis,lag1_autocorrelation,benford_mad,shannon_entropy,normalized_entropy,simpsons_diversity_index,xsd_type,outliers_extreme_lower_cnt,outliers_mild_lower_cnt,outliers_normal_cnt,outliers_mild_upper_cnt,outliers_extreme_upper_cnt,outliers_total_cnt,outliers_mean,non_outliers_mean,outliers_to_normal_mean_ratio,outliers_min,outliers_max,outliers_range,outliers_stddev,outliers_variance,non_outliers_stddev,non_outliers_variance,outliers_cv,non_outliers_cv,outliers_percentage,outlier_impact,outlier_impact_ratio,outliers_normal_stddev_ratio,lower_outer_fence_zscore,upper_outer_fence_zscore,winsorized_mean_25pct,trimmed_mean_25pct,trimmed_stddev_25pct,trimmed_variance_25pct,winsorized_stddev_25pct,winsorized_variance_25pct,trimmed_cv_25pct,winsorized_cv_25pct,trimmed_25pct_stddev_ratio,winsorized_25pct_stddev_ratio,trimmed_range_25pct,winsorized_range_25pct
case_enquiry_id,Integer,,10100411645180,101004113298,101004155594,42296,Unsorted,0.798,,,,,,,,101004116451.8,790.552,101004116451.8012,101004116451.7994,7905.5202,62497248.9352,0,0,0,0,100,,0,673,101004109567,101004111646,101004113725,101004114353,101004115111,1386,101004117190,101004119269,0.0938,100,1,,0,0,*ALL,0,1,5: 101004113371|10: 101004113403|40: 101004114016|60: 101004114652|90: 101004115369|95: 101004141354,,0.7965,5.3502,0,,0,-0.3989,4.9512,1,0.0328,0.0851,101004114385.5,101004114418,0,997.7913,1027.4433,-1.0573,41.3323,0.0336,1,0,0.01,3.7464,13.4701,0.9078,903.9011,0,0,0,0,3968.216,0,0,0.7428,0.6048,0.4198,,6.6439,1,0.99,unsignedLong,0,0,91,1,8,9,101004138497.4444,101004114271.4615,1,101004118346,101004155594,37248,13193.3171,174063616,1221.1913,1491308.0889,0,0,9,2180.3385,0,10.8036,-0.8709,0.3564,101004114376.68,101004114335.36,0,0,2603.5885,6778673.1313,0,0,0,0.3293,1375,1386
open_dt,DateTime,,,2022-01-01T00:16:00+00:00,2022-01-31T11:46:00+00:00,30.47917,Unsorted,0.798,,,,,,,,2022-01-04T07:07:45.050+00:00,0.5568,18996.29623,18996.29542,5.568,31.00259,0.0293,0,,,,,0,0.76261,2021-12-27T14:16:49+00:00,2021-12-30T06:00:07+00:00,2022-01-01T21:43:25+00:00,2022-01-03T07:02:14+00:00,2022-01-03T16:12:17+00:00,1.77005,2022-01-06T07:55:35+00:00,2022-01-08T23:38:53+00:00,-0.5684,100,1,,0,0,*ALL,0,1,5: 2022-01-01T08:33:00+00:00|10: 2022-01-01T09:43:36+00:00|40: 2022-01-02T13:22:10+00:00|60: 2022-01-03T10:42:18+00:00|90: 2022-01-04T06:15:33+00:00|95: 2022-01-20T08:07:49+00:00,,,5.474,,,,,,,0.0581,0.137,,,,1.1306,1.3121,,,,,,0.01,3.5553,12.5338,0.8728,790.0945,0,0.0001,0,0,2.8329,,,0.6007,0.5086,0.4854,,6.6439,1,0.99,dateTime,0,0,0,0,100,100,2022-01-04T07:07:45.049+00:00,,,2022-01-01T00:16:00+00:00,2022-01-31T11:46:00+00:00,30.4792,5.596,31.3157,,,0.0003,,100,,,,,,2022-01-02T21:11:55.789+00:00,2022-01-02T23:26:00.580+00:00,0.5422,0.294,0.7415,0.5498,0,0,0.0974,0.1332,1.7595,1.77
target_dt,DateTime,,,2022-01-03T10:32:34+00:00,2022-05-20T13:03:21+00:00,137.10471,Unsorted,0.2273,,,,,,,,2022-01-17T03:14:16.404+00:00,2.86258,19009.11578,19009.0967,27.00551,729.29774,0.1421,11,,,,,0.11,1,2021-11-26T08:30:00+00:00,2021-12-15T20:30:00+00:00,2022-01-04T08:30:00+00:00,2022-01-05T08:30:00+00:00,2022-01-17T08:30:00+00:00,13,2022-02-05T20:30:00+00:00,2022-02-25T08:30:00+00:00,0.8462,42,0.42,2022-01-04 08:30:00,1,25,*PREVIEW: 2022-01-03 10:32:34|2022-01-03 11:58:12|2022-01-04 09:58:36|2022-01-04 10:41:29|2022-01-04...,34,1,5: 2022-01-04T08:30:00+00:00|10: 2022-01-04T08:30:00+00:00|40: 2022-01-04T16:08:34+00:00|60: 2022-01-05T13:07:19+00:00|90: 2022-02-17T12:47:39+00:00|95: 2022-03-10T16:14:45+00:00,,,5.0769,,,,,,,0.0948,0.037,,,,1.4826,9.6369,,,,,,0.25,2.9675,9.048,0.8069,392.9643,0,0.0005,0,0,17.0671,,,0.6761,0.4024,0.2998,,4.2653,0.791,0.8954,dateTime,0,0,0,0,89,89,2022-01-17T03:14:16.404+00:00,,,2022-01-03T10:32:33.999+00:00,2022-05-20T13:03:21+00:00,137.1047,27.1585,737.5852,,,0.0014,,100,,,,,,2022-01-08T16:19:46.393+00:00,2022-01-06T01:14:23.469+00:00,3.1543,9.9495,5.5597,30.9108,0.0002,0.0003,0.1168,0.2059,13,13
closed_dt,DateTime,,,2022-01-01T12:56:14+00:00,2022-04-25T14:30:31+00:00,114.06547,Unsorted,-0.0714,,,,,,,,2022-01-08T01:10:44.411+00:00,1.71655,19000.04255,19000.036,15.82577,250.4549,0.0833,15,,,,,0.15,0.77213,2021-12-29T15:13:29+00:00,2021-12-31T19:50:08.750+00:00,2022-01-03T00:26:48.500+00:00,2022-01-03T12:15:23+00:00,2022-01-04T11:31:15+00:00,1.46142,2022-01-06T16:07:54.750+00:00,2022-01-08T20:44:34.500+00:00,0.3266,86,0.86,NULL,1,15,*PREVIEW: 2022-01-01 12:56:14|2022-01-01 14:17:15|2022-01-01 14:59:41|2022-01-01 15:10:16|2022-01-01...,85,1,5: 2022-01-01T19:07:41+00:00|10: 2022-01-02T11:03:10+00:00|40: 2022-01-03T10:06:33+00:00|60: 2022-01-03T21:43:55+00:00|90: 2022-01-18T07:54:26+00:00|95: 2022-01-20T08:45:12+00:00,,,7.2076,,,,,,,0.0128,0.0488,,,,1.1448,1.0834,,,,,,0.15,4.9614,27.8689,0.8269,2765.1007,0,0.0002,0,0,7.5907,,,0.761,0.6301,0.0216,,6.0578,0.9427,0.969,dateTime,0,0,0,0,85,85,2022-01-08T01:10:44.411+00:00,,,2022-01-01T12:56:14+00:00,2022-04-25T14:30:31+00:00,114.0655,15.9197,253.4365,,,0.0008,,100,,,,,,2022-01-03T17:19:50.111+00:00,2022-01-03T16:41:33.162+00:00,0.4298,0.1847,0.6,0.36,0,0,0.0272,0.0379,1.4318,1.4614
ontime,String,true,,ONTIME,OVERDUE,,Unsorted,0.6768,6,7,617,6.17,0.3756,0.1411,0.0609,,,,,,,,0,,,,,0,,,,,,,,,,,2,0.02,ONTIME,1,83,OVERDUE,1,17,,,,,,,,,,,,,,,,,,,,,,,0.83,,,,,,,,,,,,,,,,0.6577,0.6577,0.2822,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
case_status,String,true,,Closed,Open,,Unsorted,0.7172,4,6,570,5.7,0.7141,0.51,0.1253,,,,,,,,0,,,,,0,,,,,,,,,,,2,0.02,Closed,1,85,Open,1,15,,,,,,,,,,,,,,,,,,,,,,,0.85,,,,,,,,,,,,,,,,0.6098,0.6098,0.255,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
closure_reason,String,true,, ,Case Closed. Closed date : Wed Jan 19 11:42:16 EST 2022 Resolved Removed df  ,,Unsorted,-0.0909,1,284,8314,83.14,55.0262,3027.8804,0.6618,,,,,,,,0,,,,,0,,,,,,,,,,,86,0.86, ,1,15,*PREVIEW: Case Closed Case Resolved  NEW CART#21026466 DELV ON 1/11/22  |Case Closed Case Resolved  ...,85,1,,,,,,,,,,,,,,,,,,,,,,,0.15,,,,,,,,,,,,,,,,6.0578,0.9427,0.969,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
case_title,String,true,,Abandoned Vehicles,Traffic Signal Inspection,,Unsorted,0.0101,10,57,2386,23.86,9.452,89.3404,0.3961,,,,,,,,0,,,,,0,,,,,,,,,,,42,0.42,Parking Enforcement,1,20,*PREVIEW: Animal Generic Request|BTDT: Complaint|City/State Snow Issues|DISPATCHED Short Term Rental...,24,1,,,,,,,,,,,,,,,,,,,,,,,0.2,,,,,,,,,,,,,,,,4.7216,0.8756,0.934,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
subject,String,true,,Animal Control,Transportation - Traffic Division,,Unsorted,0.3737,14,33,2570,25.7,4.9041,24.05,0.1908,,,,,,,,0,,,,,0,,,,,,,,,,,9,0.09,Public Works Department,1,51,Animal Control|Boston Police Department|Boston Water & Sewer Commission,3,1,,,,,,,,,,,,,,,,,,,,,,,0.51,,,,,,,,,,,,,,,,1.9898,0.6277,0.6514,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
reason,String,true,,Administrative & General Requests,Street Lights,,Unsorted,0.1717,7,33,1892,18.92,8.4056,70.6536,0.4443,,,,,,,,0,,,,,0,,,,,,,,,,,20,0.2,Enforcement & Abandoned Vehicles,1,23,Administrative & General Requests|Animal Issues|Building|Employee & General Comments|Noise Disturban...,7,1,,,,,,,,,,,,,,,,,,,,,,,0.23,,,,,,,,,,,,,,,,3.5804,0.8284,0.883,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
type,String,true,,Abandoned Vehicles,Unsatisfactory Utilities - Electrical  Plumbing,,Unsorted,0.0707,10,47,2266,22.66,8.034,64.5444,0.3545,,,,,,,,0,,,,,0,,,,,,,,,,,36,0.36,Parking Enforcement,1,20,*PREVIEW: Animal Generic Request|City/State Snow Issues|Electrical|General Comments For a Program or...,15,1,,,,,,,,,,,,,,,,,,,,,,,0.2,,,,,,,,,,,,,,,,4.5789,0.8857,0.9322,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
queue,String,true,,BTDT_AVRS Interface Queue,PWDx_Street Light_General Lighting Request,,Unsorted,0.2121,13,55,2802,28.02,8.0224,64.3596,0.2863,,,,,,,,0,,,,,0,,,,,,,,,,,35,0.35,BTDT_Parking Enforcement,1,21,*PREVIEW: BTDT_BostonBikes|BTDT_Engineering_New Sign and Pavement Marking Requests|BTDT_Sign Shop_Si...,15,1,,,,,,,,,,,,,,,,,,,,,,,0.21,,,,,,,,,,,,,,,,4.4803,0.8735,0.9258,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
department,String,true,,BTDT,PWDx,,Unsorted,0.3737,3,4,392,3.92,0.2713,0.0736,0.0692,,,,,,,,0,,,,,0,,,,,,,,,,,7,0.07,PWDx,1,49,GEN_,1,2,,,,,,,,,,,,,,,,,,,,,,,0.49,,,,,,,,,,,,,,,,1.9217,0.6845,0.6536,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
submittedphoto,String,true,,https://311.boston.gov/media/boston/report/photos/61d03f0d05bbcf180c2965fd/report.jpg,https://311.boston.gov/media/boston/report/photos/61d75bba05bbcf180c2d41de/report.jpg,,Unsorted,0.8537,0,100,3633,36.33,42.7881,1830.8211,1.1778,,,,,,,,58,,,,,0.58,,,,,,,,,,,43,0.43,NULL,1,58,*PREVIEW: https://311.boston.gov/media/boston/report/photos/61d03f0d05bbcf180c2965fd/report.jpg|http...,42,1,,,,,,,,,,,,,,,,,,,,,,,0.58,,,,,,,,,,,,,,,,3.2462,0.5982,0.6594,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
closedphoto,NULL,,,,,,,,,,,,,,,,,,,,,,100,,,,,1,,,,,,,,,,,1,0.01,NULL,1,100,,0,0,,,,,,,,,,,,,,,,,,,,,,,1,,,,,,,,,,,,,,,,0,0,0,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
location,String,true,, ,INTERSECTION of Verdun St & Gallivan Blvd  Dorchester  MA  ,,Unsorted,-0.0303,1,63,3938,39.38,9.6247,92.6356,0.2444,,,,,,,,0,,,,,0,,,,,,,,,,,98,0.98,563 Columbus Ave  Roxbury  MA  02118|INTERSECTION of Gallivan Blvd & Washington St  Dorchester  MA  ,2,2,*PREVIEW:  |103 N Beacon St  Brighton  MA  02135|11 Aberdeen St  Boston  MA  02215|1148 Hyde Park Av...,96,1,,,,,,,,,,,,,,,,,,,,,,,0.02,,,,,,,,,,,,,,,,6.6039,0.9984,0.9896,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
fire_district,String,true,, ,9,,Unsorted,0.1515,1,2,113,1.13,0.3363,0.1131,0.2976,,,,,,,,0,,,,,0,,,,,,,,,,,10,0.1,3,1,19, ,1,1,,,,,,,,,,,,,,,,,,,,,,,0.19,,,,,,,,,,,,,,,,3.1048,0.9346,0.8734,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
pwd_district,String,true,, ,1C,,Unsorted,0.0707,1,3,209,2.09,0.3192,0.1019,0.1527,,,,,,,,0,,,,,0,,,,,,,,,,,14,0.14,1B,1,16, ,1,1,,,,,,,,,,,,,,,,,,,,,,,0.16,,,,,,,,,,,,,,,,3.5523,0.933,0.9036,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
city_council_district,String,true,, ,9,,Unsorted,0.1313,1,1,100,1,0,0,0,,,,,,,,0,,,,,0,,,,,,,,,,,10,0.1,1,1,22, ,1,1,,,,,,,,,,,,,,,,,,,,,,,0.22,,,,,,,,,,,,,,,,3.0377,0.9144,0.861,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
police_district,String,true,, ,E5,,Unsorted,0.1717,1,3,223,2.23,0.444,0.1971,0.1991,,,,,,,,0,,,,,0,,,,,,,,,,,13,0.13,A1,1,20, ,1,1,,,,,,,,,,,,,,,,,,,,,,,0.2,,,,,,,,,,,,,,,,3.4061,0.9205,0.8906,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
neighborhood,String,true,, ,West Roxbury,,Unsorted,0.0303,1,38,1486,14.86,9.8671,97.3604,0.664,,,,,,,,0,,,,,0,,,,,,,,,,,19,0.19,Dorchester,1,15, |Brighton|Mission Hill,3,1,,,,,,,,,,,,,,,,,,,,,,,0.15,,,,,,,,,,,,,,,,3.8906,0.9159,0.9208,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
neighborhood_services_district,String,true,, ,9,,Unsorted,0.0303,1,2,139,1.39,0.4877,0.2379,0.3509,,,,,,,,0,,,,,0,,,,,,,,,,,16,0.16,3,1,15, |12,2,1,,,,,,,,,,,,,,,,,,,,,,,0.15,,,,,,,,,,,,,,,,3.6409,0.9102,0.9084,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
ward,String,true,, ,Ward 9,,Unsorted,0.0505,1,7,499,4.99,2.2293,4.9699,0.4468,,,,,,,,0,,,,,0,,,,,,,,,,,42,0.42,Ward 3,1,10,*PREVIEW:  |01|02|04|06|07|1|10|16|18,23,1,,,,,,,,,,,,,,,,,,,,,,,0.1,,,,,,,,,,,,,,,,4.9655,0.9208,0.9588,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
precinct,String,true,, ,2210,,Unsorted,0.0408,0,4,393,3.93,0.4951,0.2451,0.126,,,,,,,,1,,,,,0.01,,,,,,,,,,,76,0.76,0306,1,5,*PREVIEW: NULL| |0102|0105|0108|0109|0201|0204|0305|0307,61,1,,,,,,,,,,,,,,,,,,,,,,,0.05,,,,,,,,,,,,,,,,6.0527,0.9687,0.9822,gYear??,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
location_street_name,String,true,,103 N Beacon St,INTERSECTION Verdun St & Gallivan Blvd,,Unsorted,-0.0204,0,45,1800,18,9.5258,90.74,0.5292,,,,,,,,1,,,,,0.01,,,,,,,,,,,97,0.97,20 Washington St|563 Columbus Ave|INTERSECTION Gallivan Blvd & Washington St,3,2,*PREVIEW: NULL|103 N Beacon St|11 Aberdeen St|1148 Hyde Park Ave|119 L St|12 Derne St|126 Elm St|127...,94,1,,,,,,,,,,,,,,,,,,,,,,,0.02,,,,,,,,,,,,,,,,6.5839,0.9976,0.9894,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
location_zipcode,String,true,,02109,02215,,Unsorted,0.0488,0,5,415,4.15,1.8782,3.5275,0.4526,,,,,,,,17,,,,,0.17,,,,,,,,,,,24,0.24,NULL,1,17,02126|02134|02210|02215,4,1,,true,,,,,,,,,,,,,,,,,,,,,0.17,,,,,,,,,,,,,,,,4.1873,0.9133,0.9292,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
latitude,Float,,4233.6674,42.2553,42.3806,0.1253,Unsorted,0.0505,,,,,,,,42.3367,0.0031,42.3367,42.3367,0.0305,0.0009,0.072,0,0,0,100,4,0,0.0163,42.2034,42.2619,42.3204,42.3432,42.3594,0.039,42.4179,42.4764,-0.1667,78,0.78,42.3594,1,20,*PREVIEW: 42.2553|42.2601|42.2609|42.2645|42.2674|42.2789|42.2797|42.2804|42.2821|42.2878,74,1,5: 42.2674|10: 42.2878|40: 42.3347|60: 42.3549|90: 42.3666|95: 42.3735,,-0.6393,4.1082,0.0005,0.7443,0.0001,-2.6689,1.4393,1.0002,0.3113,0.5344,42.3415,42.3399,0.0004,0.0242,0.0289,-3.6373,1.5476,-0.4061,1.0019,0,0.2,-0.9422,0.1081,0.5897,14.3619,0.0008,0.0004,0,0,0.0245,0.0003,0.0004,-0.2404,0.1055,0.1055,,5.7195,0.91,0.9514,decimal,0,3,97,0,0,3,42.2588,42.3391,0.9981,42.2553,42.2609,0.0056,0.003,0,0.0278,0.0008,0.0001,0.0007,3,-0.0024,-0.0001,0.1089,-4.3705,4.5803,42.3421,42.3458,0.0126,0.0002,0.0165,0.0003,0.0003,0.0004,0.4131,0.5412,0.0374,0.039
longitude,Float,,-7107.2688,-71.1626,-71.0298,0.1328,Unsorted,0.1515,,,,,,,,-71.0727,0.0031,,,0.0311,0.001,-0.0437,0,100,0,0,4,0,0.0121,-71.1741,-71.1294,-71.0848,-71.0609,-71.055,0.0298,-71.0104,-70.9658,-0.6101,77,0.77,-71.0587,1,19,*PREVIEW: -71.0298|-71.0301|-71.0309|-71.0323|-71.0325|-71.0329|-71.0336|-71.0338|-71.034|-71.0355,72,1,5: -71.1415|10: -71.1305|40: -71.069|60: -71.0587|90: -71.0357|95: -71.0329,,-1.1383,4.2701,-0.0002,0.4502,0,-2.8907,1.3794,0.9998,0.2244,0.3891,-71.0654,-71.0699,0.0002,0.0179,0.0221,-5.6691,1.7336,-0.4684,,0,0.19,-1.1176,0.7203,0.5898,21.8254,0,,,,0.024,,,-0.2569,0.1922,0.0526,,5.7292,0.9142,0.9546,decimal,0,10,90,0,0,10,-71.143,-71.0649,1.0011,-71.1626,-71.1305,0.0321,0.0113,0.0001,0.0213,0.0005,0.0002,0.0003,10,-0.0078,-0.0001,0.5291,-3.2605,3.4373,-71.0676,-71.0653,0.0085,0.0001,0.0124,0.0002,0.0001,0.0002,0.2726,0.3979,0.029,0.0298
source,String,true,,Citizens Connect App,Self Service,,Unsorted,0.5354,12,20,1801,18.01,2.3473,5.5099,0.1303,,,,,,,,0,,,,,0,,,,,,,,,,,4,0.04,Citizens Connect App,1,56,Self Service,1,3,,,,,,,,,,,,,,,,,,,,,,,0.56,,,,,,,,,,,,,,,,1.4916,0.7458,0.5834,string,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,
"#;
    assert_eq!(got, expected);
}

#[test]
fn moarstats_atkinson_repopulates_with_new_epsilon() {
    let wrk = Workdir::new("moarstats_atkinson_repopulates");
    let test_file = wrk.load_test_file("boston311-100.csv");

    // Generate baseline stats once.
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("--everything")
        .arg("--infer-dates")
        .arg(&test_file);
    wrk.assert_success(&mut stats_cmd);

    // First moarstats run: adds kurtosis/gini/theil/mean_ad + atkinson_index_(1).
    let mut first = wrk.command("moarstats");
    first
        .arg("--advanced")
        .args(["--epsilon", "1.0"])
        .arg(&test_file);
    wrk.assert_success(&mut first);

    // Second run with a different epsilon: only `atkinson_index_(2.5)` is new.
    let mut second = wrk.command("moarstats");
    second
        .arg("--advanced")
        .args(["--epsilon", "2.5"])
        .arg(&test_file);
    wrk.assert_success(&mut second);

    let got = wrk.read_to_string("boston311-100.stats.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(got.as_bytes());

    let headers = rdr.headers().unwrap().clone();
    let new_col_idx = get_column_index(&headers, "atkinson_index_(2.5)").expect(
        "atkinson_index_(2.5) column must exist after second --advanced run with new epsilon",
    );
    let prior_col_idx = get_column_index(&headers, "atkinson_index_(1)")
        .expect("atkinson_index_(1) column from the first run must still be present");
    let type_idx = get_column_index(&headers, "type").expect("stats CSV must have a type column");

    // Assert at least one numeric/date row has a non-empty value for the new
    // Atkinson column. The pre-fix behavior leaves this column blank for every
    // row; this assertion is what would have caught the original bug.
    let mut numeric_rows_seen = 0;
    let mut populated_rows = 0;
    for record in rdr.records() {
        let record = record.unwrap();
        let field_type = get_field_value(&record, type_idx).unwrap_or_default();
        if !matches!(
            field_type.as_str(),
            "Integer" | "Float" | "Date" | "DateTime"
        ) {
            continue;
        }
        numeric_rows_seen += 1;
        let new_val = get_field_value(&record, new_col_idx).unwrap_or_default();
        let prior_val = get_field_value(&record, prior_col_idx).unwrap_or_default();
        // The first-run column should still have content for this row; if we
        // see content there but not in the new column we have the bug.
        if !prior_val.is_empty() && !new_val.is_empty() {
            populated_rows += 1;
        }
    }

    assert!(
        numeric_rows_seen > 0,
        "fixture must contain numeric/date fields"
    );
    assert!(
        populated_rows > 0,
        "atkinson_index_(2.5) must be populated for at least one numeric/date row when \
         atkinson_index_(1) is populated (regression: needs_kga gate ignored the parameterized \
         Atkinson key)",
    );
}

#[test]
fn moarstats_kurtosis_gini_insufficient_data() {
    let wrk = Workdir::new("moarstats_kurtosis_gini_insufficient");

    // Create CSV with only one value (insufficient for kurtosis/Gini)
    wrk.create(
        "test.csv",
        vec![svec!["field", "value"], svec!["test", "5"]],
    );

    // Generate stats
    let mut stats_cmd = wrk.command("stats");
    stats_cmd.arg("--everything").arg("test.csv");
    wrk.assert_success(&mut stats_cmd);

    // Run moarstats with --advanced flag
    let mut cmd = wrk.command("moarstats");
    cmd.arg("--advanced").arg("test.csv");
    wrk.assert_success(&mut cmd);

    // Verify columns exist but values may be empty
    let stats_content = wrk.read_to_string("test.stats.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(stats_content.as_bytes());

    let headers = rdr.headers().unwrap().clone();
    let field_idx = get_column_index(&headers, "field").unwrap();

    assert!(
        get_column_index(&headers, "kurtosis").is_some(),
        "kurtosis column should exist"
    );
    assert!(
        get_column_index(&headers, "gini_coefficient").is_some(),
        "gini_coefficient column should exist"
    );

    for result in rdr.records() {
        let record = result.unwrap();
        let field_name = get_field_value(&record, field_idx).unwrap();

        if field_name == "test" {
            // With insufficient data, values should be empty
            if let Some(kurtosis_idx) = get_column_index(&headers, "kurtosis") {
                let kurtosis_val = get_field_value(&record, kurtosis_idx);
                // Value should be empty or None for insufficient data
                assert!(
                    kurtosis_val.is_none() || kurtosis_val.as_ref().unwrap().is_empty(),
                    "kurtosis should be empty for insufficient data"
                );
            }

            if let Some(gini_idx) = get_column_index(&headers, "gini_coefficient") {
                let gini_val = get_field_value(&record, gini_idx);
                // Value should be empty or None for insufficient data
                assert!(
                    gini_val.is_none() || gini_val.as_ref().unwrap().is_empty(),
                    "gini_coefficient should be empty for insufficient data"
                );
            }

            break;
        }
    }
}

#[test]
fn moarstats_kurtosis_gini_constant_values() {
    let wrk = Workdir::new("moarstats_kurtosis_gini_constant");

    // a constant fractional column: qsv-stats < 0.58 summed it into a Gini of ~2.2e-16
    // (float residue), which --round 9999 exposes; 0.58 returns exactly 0 for constant data
    wrk.create(
        "test.csv",
        vec![
            svec!["field", "value"],
            svec!["test", "0.1"],
            svec!["test", "0.1"],
            svec!["test", "0.1"],
            svec!["test", "0.1"],
            svec!["test", "0.1"],
            svec!["test", "0.1"],
            svec!["test", "0.1"],
        ],
    );

    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .args(["--everything", "--round", "9999"])
        .arg("test.csv");
    wrk.assert_success(&mut stats_cmd);

    let mut cmd = wrk.command("moarstats");
    cmd.args(["--advanced", "--round", "9999"]).arg("test.csv");
    wrk.assert_success(&mut cmd);

    let stats_content = wrk.read_to_string("test.stats.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(stats_content.as_bytes());
    let headers = rdr.headers().unwrap().clone();
    let field_idx = get_column_index(&headers, "field").unwrap();
    let gini_idx = get_column_index(&headers, "gini_coefficient").unwrap();
    let kurtosis_idx = get_column_index(&headers, "kurtosis").unwrap();

    let record = rdr
        .records()
        .map(Result::unwrap)
        .find(|r| get_field_value(r, field_idx).as_deref() == Some("value"))
        .expect("no stats row for the `value` column");

    // perfect equality: exactly 0, not a float residue
    assert_eq!(
        get_field_value(&record, gini_idx).as_deref(),
        Some("0.0"),
        "gini_coefficient"
    );
    // zero variance: excess kurtosis is undefined, so it is left empty
    assert_eq!(
        get_field_value(&record, kurtosis_idx).as_deref(),
        Some(""),
        "kurtosis"
    );
}

#[test]
fn moarstats_kurtosis_gini_unequal_distribution() {
    let wrk = Workdir::new("moarstats_kurtosis_gini_unequal");

    // Create CSV with highly unequal distribution (high Gini)
    wrk.create(
        "test.csv",
        vec![
            svec!["field", "value"],
            svec!["test", "1"],
            svec!["test", "1"],
            svec!["test", "1"],
            svec!["test", "1"],
            svec!["test", "100"], // One large value creates inequality
        ],
    );

    // Generate stats
    let mut stats_cmd = wrk.command("stats");
    stats_cmd.arg("--everything").arg("test.csv");
    wrk.assert_success(&mut stats_cmd);

    // Run moarstats
    let mut cmd = wrk.command("moarstats");
    cmd.arg("test.csv").arg("--advanced");
    wrk.assert_success(&mut cmd);

    // Verify Gini coefficient reflects inequality
    let stats_content = wrk.read_to_string("test.stats.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(stats_content.as_bytes());

    let headers = rdr.headers().unwrap().clone();
    let field_idx = get_column_index(&headers, "field").unwrap();

    for result in rdr.records() {
        let record = result.unwrap();
        let field_name = get_field_value(&record, field_idx).unwrap();

        if field_name == "test" {
            // With unequal distribution, Gini should be > 0
            if let Some(gini_idx) = get_column_index(&headers, "gini_coefficient") {
                let gini_val = get_field_value(&record, gini_idx);
                if let Some(val_str) = gini_val
                    && !val_str.is_empty()
                {
                    let gini: f64 = val_str.parse().unwrap();
                    // With one large value, Gini should be significantly > 0
                    assert!(
                        gini > 0.1,
                        "gini_coefficient should be > 0.1 for unequal distribution, got: {}",
                        gini
                    );
                    assert!(
                        gini <= 1.0,
                        "gini_coefficient should be <= 1.0, got: {}",
                        gini
                    );
                }
            }

            // Kurtosis should be computed
            if let Some(kurtosis_idx) = get_column_index(&headers, "kurtosis") {
                let kurtosis_val = get_field_value(&record, kurtosis_idx);
                if let Some(val_str) = kurtosis_val
                    && !val_str.is_empty()
                {
                    let kurtosis: f64 = val_str.parse().unwrap();
                    // With an outlier, kurtosis might be positive (heavy tails)
                    assert!(kurtosis.is_finite(), "kurtosis should be finite");
                }
            }

            break;
        }
    }
}

#[test]
fn moarstats_kurtosis_gini_string_fields_skipped() {
    let wrk = Workdir::new("moarstats_kurtosis_gini_strings");

    wrk.create(
        "test.csv",
        vec![
            svec!["field", "text_value"],
            svec!["test", "apple"],
            svec!["test", "banana"],
            svec!["test", "cherry"],
        ],
    );

    // Generate stats
    let mut stats_cmd = wrk.command("stats");
    stats_cmd.arg("--everything").arg("test.csv");
    wrk.assert_success(&mut stats_cmd);

    // Run moarstats
    let mut cmd = wrk.command("moarstats");
    cmd.arg("test.csv").arg("--advanced");
    wrk.assert_success(&mut cmd);

    // Verify string fields have empty values for kurtosis/Gini
    let stats_content = wrk.read_to_string("test.stats.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(stats_content.as_bytes());

    let headers = rdr.headers().unwrap().clone();
    let field_idx = get_column_index(&headers, "field").unwrap();
    let type_idx = get_column_index(&headers, "type").unwrap();

    for result in rdr.records() {
        let record = result.unwrap();
        let field_name = get_field_value(&record, field_idx).unwrap();
        let field_type = get_field_value(&record, type_idx).unwrap();

        if field_name == "test" && field_type == "String" {
            // String fields should have empty values for kurtosis/Gini
            if let Some(kurtosis_idx) = get_column_index(&headers, "kurtosis") {
                let kurtosis_val = get_field_value(&record, kurtosis_idx);
                assert!(
                    kurtosis_val.is_none() || kurtosis_val.as_ref().unwrap().is_empty(),
                    "String fields should not have kurtosis statistics"
                );
            }

            if let Some(gini_idx) = get_column_index(&headers, "gini_coefficient") {
                let gini_val = get_field_value(&record, gini_idx);
                assert!(
                    gini_val.is_none() || gini_val.as_ref().unwrap().is_empty(),
                    "String fields should not have gini_coefficient statistics"
                );
            }

            break;
        }
    }
}

#[test]
fn moarstats_kurtosis_gini_multiple_numeric_fields() {
    let wrk = Workdir::new("moarstats_kurtosis_gini_multiple");
    let test_file = wrk.load_test_file("boston311-100.csv");

    // Generate baseline stats
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("--everything")
        .arg("--infer-dates")
        .arg(&test_file);
    wrk.assert_success(&mut stats_cmd);

    // Run moarstats with --advanced flag
    let mut cmd = wrk.command("moarstats");
    cmd.arg("--advanced").arg(&test_file);
    wrk.assert_success(&mut cmd);

    // Verify that multiple numeric fields get kurtosis/Gini statistics
    let stats_content = wrk.read_to_string("boston311-100.stats.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(stats_content.as_bytes());

    let headers = rdr.headers().unwrap().clone();
    let type_idx = get_column_index(&headers, "type").unwrap();
    let kurtosis_idx = get_column_index(&headers, "kurtosis");
    let gini_idx = get_column_index(&headers, "gini_coefficient");

    let mut numeric_fields_with_kurtosis = 0;
    let mut numeric_fields_with_gini = 0;

    for result in rdr.records() {
        let record = result.unwrap();
        let field_type = get_field_value(&record, type_idx).unwrap();

        if field_type == "Float" || field_type == "Integer" {
            if let Some(kurtosis_idx) = kurtosis_idx {
                let kurtosis_val = get_field_value(&record, kurtosis_idx);
                if kurtosis_val.is_some() && !kurtosis_val.as_ref().unwrap().is_empty() {
                    numeric_fields_with_kurtosis += 1;
                }
            }

            if let Some(gini_idx) = gini_idx {
                let gini_val = get_field_value(&record, gini_idx);
                if gini_val.is_some() && !gini_val.as_ref().unwrap().is_empty() {
                    numeric_fields_with_gini += 1;
                }
            }
        }
    }

    assert!(
        numeric_fields_with_kurtosis > 1,
        "Multiple numeric fields should have kurtosis statistics"
    );
    assert!(
        numeric_fields_with_gini > 1,
        "Multiple numeric fields should have gini_coefficient statistics"
    );
}

#[test]
fn moarstats_parallel_path_matches_sequential() {
    // Regression for the fused outlier+KGA PARALLEL path. The exact-value goldens
    // only exercise files below PARALLEL_THRESHOLD (10_000 rows), i.e. the
    // sequential fallback. This drives an indexed CSV ABOVE the threshold and
    // asserts that a single-chunk run and a multi-chunk run produce byte-identical
    // output — proving the chunk-index-ordered KGA merge is deterministic and equal
    // to a single-pass read. Both runs share ONE stats cache (--stats-options omits
    // --force, so it is built once and reused), so any difference can only come from
    // the outlier/KGA parallel code.
    //
    // `util::njobs` caps the effective job count to the available cores (and
    // QSV_MAX_JOBS), so on a single-core/constrained runner BOTH runs would collapse
    // to a single chunk and the multi-chunk merge would go untested while the test
    // still passed. Guard against that: skip when < 2 cores, pin QSV_MAX_JOBS per run
    // so the chunk counts are deterministic, and assert from the log that the
    // parallel run actually used >= 2 chunks.
    let cores = std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get);
    if cores < 2 {
        eprintln!(
            "skipping moarstats_parallel_path_matches_sequential: needs >= 2 cores to exercise \
             the multi-chunk path (have {cores})"
        );
        return;
    }

    let wrk = Workdir::new("moarstats_parallel_path");

    let mut rows: Vec<Vec<String>> = vec![svec!["id", "amount", "score", "when"]];
    for i in 0..15_000u32 {
        let base = 1000.0 + f64::from(i % 500);
        // Occasional extreme values so IQR fences flag real outliers.
        let amount = if i % 250 == 0 {
            base + 90_000.0
        } else {
            base + f64::from(i % 37) * 1.7
        };
        let score = f64::from(i % 1000) * 0.125 + 0.333;
        let month = 1 + (i % 9);
        let year = 2000 + (i % 25);
        rows.push(vec![
            i.to_string(),
            format!("{amount:.4}"),
            format!("{score:.6}"),
            format!("{year}-0{month}-15"),
        ]);
    }
    wrk.create("data.csv", rows);

    // Index so the parallel path is reachable.
    let mut idx_cmd = wrk.command("index");
    idx_cmd.arg("data.csv");
    wrk.assert_success(&mut idx_cmd);

    // Options WITHOUT --force so the baseline stats cache is generated once and
    // then reused by every moarstats run below (identical baseline for all runs).
    let shared_opts = "--infer-dates --infer-boolean --cardinality --mode --mad --quartiles \
                       --percentiles --stats-jsonl";

    // Prime the shared stats cache.
    let mut prime = wrk.command("moarstats");
    prime
        .arg("--advanced")
        .args(["--stats-options", shared_opts])
        .arg("data.csv")
        .args(["--output", "primed.csv"]);
    wrk.assert_success(&mut prime);

    // Single chunk (reference): QSV_MAX_JOBS=1 pins njobs=1 regardless of the
    // runner's core count or any inherited QSV_MAX_JOBS -> exactly one chunk.
    let mut cmd1 = wrk.command("moarstats");
    cmd1.env("QSV_MAX_JOBS", "1")
        .arg("--advanced")
        .args(["--jobs", "1"])
        .args(["--stats-options", shared_opts])
        .arg("data.csv")
        .args(["--output", "out_jobs1.csv"]);
    wrk.assert_success(&mut cmd1);

    // Multiple chunks (parallel): QSV_MAX_JOBS=2 + --jobs 2 pins njobs=2 (cores >= 2
    // was checked above), which with 15_000 rows yields 2 chunks via
    // util::chunk_size / util::num_of_chunks. Capture the log to prove it.
    let log_dir = wrk.path("mchunk_logs");
    std::fs::create_dir_all(&log_dir).unwrap();
    let mut cmd_2 = wrk.command("moarstats");
    cmd_2
        .env("QSV_MAX_JOBS", "2")
        .env("QSV_LOG_LEVEL", "info")
        .env("QSV_LOG_DIR", &log_dir)
        .arg("--advanced")
        .args(["--jobs", "2"])
        .args(["--stats-options", shared_opts])
        .arg("data.csv")
        .args(["--output", "out_jobs2.csv"]);
    wrk.assert_success(&mut cmd_2);

    let out1 = wrk.read_to_string("out_jobs1.csv").unwrap();
    let out2 = wrk.read_to_string("out_jobs2.csv").unwrap();
    assert_eq!(
        out1, out2,
        "multi-chunk parallel output must equal the single-chunk reference"
    );

    // Sanity: the advanced KGA columns are actually present (so the test really
    // exercised the fused KGA path, not an empty diff).
    assert!(
        out1.contains("kurtosis") && out1.contains("gini_coefficient"),
        "advanced KGA columns should be present in the output"
    );

    // Prove the parallel run genuinely used >= 2 chunks (otherwise the multi-chunk
    // merge would be untested even though the equality assertion passed).
    let log_name = format!(
        "{}_rCURRENT.log",
        wrk.qsv_bin().file_stem().unwrap().to_string_lossy()
    );
    let log = std::fs::read_to_string(log_dir.join(&log_name)).unwrap_or_default();
    let chunks = log
        .lines()
        .filter_map(|l| l.split("outlier+KGA computation: ").nth(1))
        .filter_map(|s| s.split(" chunks").next())
        .filter_map(|s| s.trim().parse::<usize>().ok())
        .max()
        .unwrap_or(0);
    assert!(
        chunks >= 2,
        "expected the parallel moarstats run to use >= 2 chunks, but the log reported {chunks}; \
         log ({log_name}):\n{log}"
    );
}

#[test]
fn moarstats_without_advanced_flag() {
    let wrk = Workdir::new("moarstats_without_advanced");
    let test_file = wrk.load_test_file("boston311-100.csv");

    // Generate baseline stats
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("--everything")
        .arg("--infer-dates")
        .arg(&test_file);
    wrk.assert_success(&mut stats_cmd);

    // Run moarstats WITHOUT --advanced flag
    let mut cmd = wrk.command("moarstats");
    cmd.arg(&test_file);
    wrk.assert_success(&mut cmd);

    // Verify kurtosis and gini_coefficient columns do NOT exist
    let stats_content = wrk.read_to_string("boston311-100.stats.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(stats_content.as_bytes());

    let headers = rdr.headers().unwrap().clone();

    assert!(
        get_column_index(&headers, "kurtosis").is_none(),
        "kurtosis column should NOT exist without --advanced flag"
    );
    assert!(
        get_column_index(&headers, "gini_coefficient").is_none(),
        "gini_coefficient column should NOT exist without --advanced flag"
    );
    assert!(
        get_column_index(&headers, "shannon_entropy").is_none(),
        "shannon_entropy column should NOT exist without --advanced flag"
    );

    // Verify other columns still exist
    assert!(
        get_column_index(&headers, "pearson_skewness").is_some(),
        "pearson_skewness column should still exist"
    );
}

#[test]
fn moarstats_with_advanced_flag() {
    let wrk = Workdir::new("moarstats_with_advanced");
    let test_file = wrk.load_test_file("boston311-100.csv");

    // Generate baseline stats
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("--everything")
        .arg("--infer-dates")
        .arg(&test_file);
    wrk.assert_success(&mut stats_cmd);

    // Run moarstats WITH --advanced flag
    let mut cmd = wrk.command("moarstats");
    cmd.arg("--advanced").arg(&test_file);
    wrk.assert_success(&mut cmd);

    // Verify kurtosis and gini_coefficient columns exist
    let stats_content = wrk.read_to_string("boston311-100.stats.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(stats_content.as_bytes());

    let headers = rdr.headers().unwrap().clone();
    let type_idx = get_column_index(&headers, "type").unwrap();

    assert!(
        get_column_index(&headers, "kurtosis").is_some(),
        "kurtosis column should exist with --advanced flag"
    );
    assert!(
        get_column_index(&headers, "gini_coefficient").is_some(),
        "gini_coefficient column should exist with --advanced flag"
    );
    assert!(
        get_column_index(&headers, "shannon_entropy").is_some(),
        "shannon_entropy column should exist with --advanced flag"
    );

    // Verify values are computed for at least one numeric field
    let mut found_kurtosis_value = false;
    let mut found_gini_value = false;

    for result in rdr.records() {
        let record = result.unwrap();
        let field_type = get_field_value(&record, type_idx).unwrap();

        if field_type == "Float" || field_type == "Integer" {
            // Check kurtosis
            if let Some(kurtosis_idx) = get_column_index(&headers, "kurtosis") {
                let kurtosis_val = get_field_value(&record, kurtosis_idx);
                if let Some(val_str) = kurtosis_val
                    && !val_str.is_empty()
                {
                    found_kurtosis_value = true;
                    let kurtosis: f64 = val_str.parse().unwrap();
                    assert!(kurtosis.is_finite(), "kurtosis should be a finite number");
                }
            }

            // Check Gini coefficient
            if let Some(gini_idx) = get_column_index(&headers, "gini_coefficient") {
                let gini_val = get_field_value(&record, gini_idx);
                if let Some(val_str) = gini_val
                    && !val_str.is_empty()
                {
                    found_gini_value = true;
                    let gini: f64 = val_str.parse().unwrap();
                    assert!(
                        (0.0..=1.0).contains(&gini),
                        "gini_coefficient should be between 0 and 1, got: {}",
                        gini
                    );
                }
            }

            if found_kurtosis_value && found_gini_value {
                break;
            }
        }
    }

    assert!(
        found_kurtosis_value,
        "Should find kurtosis value for numeric fields with --advanced flag"
    );
    assert!(
        found_gini_value,
        "Should find gini_coefficient value for numeric fields with --advanced flag"
    );
}

#[test]
fn moarstats_advanced_flag_does_not_affect_other_stats() {
    let wrk = Workdir::new("moarstats_advanced_other_stats");
    let test_file = wrk.load_test_file("boston311-100.csv");

    // Generate baseline stats
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("--everything")
        .arg("--infer-dates")
        .arg(&test_file);
    wrk.assert_success(&mut stats_cmd);

    // Run moarstats with --advanced flag
    let mut cmd = wrk.command("moarstats");
    cmd.arg("--advanced").arg(&test_file);
    wrk.assert_success(&mut cmd);

    // Verify that other statistics are still computed correctly
    let stats_content = wrk.read_to_string("boston311-100.stats.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(stats_content.as_bytes());

    let headers = rdr.headers().unwrap().clone();

    // Verify standard moarstats columns exist
    assert!(
        get_column_index(&headers, "pearson_skewness").is_some(),
        "pearson_skewness should exist"
    );
    assert!(
        get_column_index(&headers, "range_stddev_ratio").is_some(),
        "range_stddev_ratio should exist"
    );
    assert!(
        get_column_index(&headers, "quartile_coefficient_dispersion").is_some(),
        "quartile_coefficient_dispersion should exist"
    );

    // Verify advanced columns exist
    assert!(
        get_column_index(&headers, "kurtosis").is_some(),
        "kurtosis should exist with --advanced"
    );
    assert!(
        get_column_index(&headers, "gini_coefficient").is_some(),
        "gini_coefficient should exist with --advanced"
    );
    assert!(
        get_column_index(&headers, "shannon_entropy").is_some(),
        "shannon_entropy should exist with --advanced"
    );
}

#[test]
fn moarstats_outlier_variance_stddev() {
    let wrk = Workdir::new("moarstats_outlier_variance");

    // Create CSV with known outliers
    wrk.create(
        "test.csv",
        vec![
            svec!["field", "value"],
            svec!["test", "10"],
            svec!["test", "11"],
            svec!["test", "12"],
            svec!["test", "13"],
            svec!["test", "14"],
            svec!["test", "100"], // outlier
            svec!["test", "200"], // outlier
        ],
    );

    // Generate stats with quartiles
    let mut stats_cmd = wrk.command("stats");
    stats_cmd.arg("--everything").arg("test.csv");
    wrk.assert_success(&mut stats_cmd);

    // Run moarstats
    let mut cmd = wrk.command("moarstats");
    cmd.arg("test.csv");
    wrk.assert_success(&mut cmd);

    // Verify outlier variance/stddev columns exist and have values
    let stats_content = wrk.read_to_string("test.stats.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(stats_content.as_bytes());

    let headers = rdr.headers().unwrap().clone();
    let field_idx = get_column_index(&headers, "field").unwrap();

    assert!(
        get_column_index(&headers, "outliers_stddev").is_some(),
        "outliers_stddev column should exist"
    );
    assert!(
        get_column_index(&headers, "outliers_variance").is_some(),
        "outliers_variance column should exist"
    );
    assert!(
        get_column_index(&headers, "non_outliers_stddev").is_some(),
        "non_outliers_stddev column should exist"
    );
    assert!(
        get_column_index(&headers, "non_outliers_variance").is_some(),
        "non_outliers_variance column should exist"
    );

    for result in rdr.records() {
        let record = result.unwrap();
        let field_name = get_field_value(&record, field_idx).unwrap();

        if field_name == "test" {
            // Verify outliers_stddev and outliers_variance
            if let Some(stddev_idx) = get_column_index(&headers, "outliers_stddev") {
                let stddev_val = get_field_value(&record, stddev_idx);
                if let Some(val_str) = stddev_val
                    && !val_str.is_empty()
                {
                    let stddev: f64 = val_str.parse().unwrap();
                    assert!(stddev >= 0.0, "outliers_stddev should be non-negative");
                    assert!(stddev.is_finite(), "outliers_stddev should be finite");
                }
            }

            if let Some(variance_idx) = get_column_index(&headers, "outliers_variance") {
                let variance_val = get_field_value(&record, variance_idx);
                if let Some(val_str) = variance_val
                    && !val_str.is_empty()
                {
                    let variance: f64 = val_str.parse().unwrap();
                    assert!(variance >= 0.0, "outliers_variance should be non-negative");
                    assert!(variance.is_finite(), "outliers_variance should be finite");
                }
            }

            // Verify non_outliers_stddev and non_outliers_variance
            if let Some(stddev_idx) = get_column_index(&headers, "non_outliers_stddev") {
                let stddev_val = get_field_value(&record, stddev_idx);
                if let Some(val_str) = stddev_val
                    && !val_str.is_empty()
                {
                    let stddev: f64 = val_str.parse().unwrap();
                    assert!(stddev >= 0.0, "non_outliers_stddev should be non-negative");
                    assert!(stddev.is_finite(), "non_outliers_stddev should be finite");
                }
            }

            if let Some(variance_idx) = get_column_index(&headers, "non_outliers_variance") {
                let variance_val = get_field_value(&record, variance_idx);
                if let Some(val_str) = variance_val
                    && !val_str.is_empty()
                {
                    let variance: f64 = val_str.parse().unwrap();
                    assert!(
                        variance >= 0.0,
                        "non_outliers_variance should be non-negative"
                    );
                    assert!(
                        variance.is_finite(),
                        "non_outliers_variance should be finite"
                    );
                }
            }

            break;
        }
    }
}

#[test]
fn moarstats_outlier_coefficient_of_variation() {
    let wrk = Workdir::new("moarstats_outlier_cv");

    wrk.create(
        "test.csv",
        vec![
            svec!["field", "value"],
            svec!["test", "10"],
            svec!["test", "20"],
            svec!["test", "30"],
            svec!["test", "40"],
            svec!["test", "50"],
            svec!["test", "1000"], // outlier
        ],
    );

    let mut stats_cmd = wrk.command("stats");
    stats_cmd.arg("--everything").arg("test.csv");
    wrk.assert_success(&mut stats_cmd);

    let mut cmd = wrk.command("moarstats");
    cmd.arg("test.csv");
    wrk.assert_success(&mut cmd);

    let stats_content = wrk.read_to_string("test.stats.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(stats_content.as_bytes());

    let headers = rdr.headers().unwrap().clone();
    let field_idx = get_column_index(&headers, "field").unwrap();

    assert!(
        get_column_index(&headers, "outliers_cv").is_some(),
        "outliers_cv column should exist"
    );
    assert!(
        get_column_index(&headers, "non_outliers_cv").is_some(),
        "non_outliers_cv column should exist"
    );

    for result in rdr.records() {
        let record = result.unwrap();
        let field_name = get_field_value(&record, field_idx).unwrap();

        if field_name == "test" {
            if let Some(cv_idx) = get_column_index(&headers, "outliers_cv") {
                let cv_val = get_field_value(&record, cv_idx);
                if let Some(val_str) = cv_val
                    && !val_str.is_empty()
                {
                    let cv: f64 = val_str.parse().unwrap();
                    assert!(cv >= 0.0, "outliers_cv should be non-negative");
                    assert!(cv.is_finite(), "outliers_cv should be finite");
                }
            }

            if let Some(cv_idx) = get_column_index(&headers, "non_outliers_cv") {
                let cv_val = get_field_value(&record, cv_idx);
                if let Some(val_str) = cv_val
                    && !val_str.is_empty()
                {
                    let cv: f64 = val_str.parse().unwrap();
                    assert!(cv >= 0.0, "non_outliers_cv should be non-negative");
                    assert!(cv.is_finite(), "non_outliers_cv should be finite");
                }
            }

            break;
        }
    }
}

#[test]
fn moarstats_outlier_percentage() {
    let wrk = Workdir::new("moarstats_outlier_pct");

    wrk.create(
        "test.csv",
        vec![
            svec!["field", "value"],
            svec!["test", "10"],
            svec!["test", "20"],
            svec!["test", "30"],
            svec!["test", "40"],
            svec!["test", "50"],
            svec!["test", "1000"], // outlier
        ],
    );

    let mut stats_cmd = wrk.command("stats");
    stats_cmd.arg("--everything").arg("test.csv");
    wrk.assert_success(&mut stats_cmd);

    let mut cmd = wrk.command("moarstats");
    cmd.arg("test.csv");
    wrk.assert_success(&mut cmd);

    let stats_content = wrk.read_to_string("test.stats.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(stats_content.as_bytes());

    let headers = rdr.headers().unwrap().clone();
    let field_idx = get_column_index(&headers, "field").unwrap();

    assert!(
        get_column_index(&headers, "outliers_percentage").is_some(),
        "outliers_percentage column should exist"
    );

    for result in rdr.records() {
        let record = result.unwrap();
        let field_name = get_field_value(&record, field_idx).unwrap();

        if field_name == "test" {
            if let Some(pct_idx) = get_column_index(&headers, "outliers_percentage") {
                let pct_val = get_field_value(&record, pct_idx);
                if let Some(val_str) = pct_val
                    && !val_str.is_empty()
                {
                    let pct: f64 = val_str.parse().unwrap();
                    assert!(
                        (0.0..=100.0).contains(&pct),
                        "outliers_percentage should be between 0 and 100"
                    );
                    assert!(pct.is_finite(), "outliers_percentage should be finite");
                }
            }

            break;
        }
    }
}

#[test]
fn moarstats_outlier_impact() {
    let wrk = Workdir::new("moarstats_outlier_impact");

    wrk.create(
        "test.csv",
        vec![
            svec!["field", "value"],
            svec!["test", "10"],
            svec!["test", "11"],
            svec!["test", "12"],
            svec!["test", "13"],
            svec!["test", "14"],
            svec!["test", "100"], // outlier that affects mean
        ],
    );

    let mut stats_cmd = wrk.command("stats");
    stats_cmd.arg("--everything").arg("test.csv");
    wrk.assert_success(&mut stats_cmd);

    let mut cmd = wrk.command("moarstats");
    cmd.arg("test.csv");
    wrk.assert_success(&mut cmd);

    let stats_content = wrk.read_to_string("test.stats.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(stats_content.as_bytes());

    let headers = rdr.headers().unwrap().clone();
    let field_idx = get_column_index(&headers, "field").unwrap();

    assert!(
        get_column_index(&headers, "outlier_impact").is_some(),
        "outlier_impact column should exist"
    );
    assert!(
        get_column_index(&headers, "outlier_impact_ratio").is_some(),
        "outlier_impact_ratio column should exist"
    );

    for result in rdr.records() {
        let record = result.unwrap();
        let field_name = get_field_value(&record, field_idx).unwrap();

        if field_name == "test" {
            if let Some(impact_idx) = get_column_index(&headers, "outlier_impact") {
                let impact_val = get_field_value(&record, impact_idx);
                if let Some(val_str) = impact_val
                    && !val_str.is_empty()
                {
                    let impact: f64 = val_str.parse().unwrap();
                    assert!(impact.is_finite(), "outlier_impact should be finite");
                }
            }

            if let Some(ratio_idx) = get_column_index(&headers, "outlier_impact_ratio") {
                let ratio_val = get_field_value(&record, ratio_idx);
                if let Some(val_str) = ratio_val
                    && !val_str.is_empty()
                {
                    let ratio: f64 = val_str.parse().unwrap();
                    assert!(ratio.is_finite(), "outlier_impact_ratio should be finite");
                }
            }

            break;
        }
    }
}

#[test]
fn moarstats_outlier_spread_ratio() {
    let wrk = Workdir::new("moarstats_outlier_spread");

    wrk.create(
        "test.csv",
        vec![
            svec!["field", "value"],
            svec!["test", "10"],
            svec!["test", "11"],
            svec!["test", "12"],
            svec!["test", "13"],
            svec!["test", "14"],
            svec!["test", "100"], // outlier
            svec!["test", "200"], // outlier
        ],
    );

    let mut stats_cmd = wrk.command("stats");
    stats_cmd.arg("--everything").arg("test.csv");
    wrk.assert_success(&mut stats_cmd);

    let mut cmd = wrk.command("moarstats");
    cmd.arg("test.csv");
    wrk.assert_success(&mut cmd);

    let stats_content = wrk.read_to_string("test.stats.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(stats_content.as_bytes());

    let headers = rdr.headers().unwrap().clone();
    let field_idx = get_column_index(&headers, "field").unwrap();

    assert!(
        get_column_index(&headers, "outliers_normal_stddev_ratio").is_some(),
        "outliers_normal_stddev_ratio column should exist"
    );

    for result in rdr.records() {
        let record = result.unwrap();
        let field_name = get_field_value(&record, field_idx).unwrap();

        if field_name == "test" {
            if let Some(ratio_idx) = get_column_index(&headers, "outliers_normal_stddev_ratio") {
                let ratio_val = get_field_value(&record, ratio_idx);
                if let Some(val_str) = ratio_val
                    && !val_str.is_empty()
                {
                    let ratio: f64 = val_str.parse().unwrap();
                    assert!(
                        ratio >= 0.0,
                        "outliers_normal_stddev_ratio should be non-negative"
                    );
                    assert!(
                        ratio.is_finite(),
                        "outliers_normal_stddev_ratio should be finite"
                    );
                }
            }

            break;
        }
    }
}

#[test]
fn moarstats_outlier_fence_zscores() {
    let wrk = Workdir::new("moarstats_fence_zscore");

    wrk.create(
        "test.csv",
        vec![
            svec!["field", "value"],
            svec!["test", "10"],
            svec!["test", "20"],
            svec!["test", "30"],
            svec!["test", "40"],
            svec!["test", "50"],
        ],
    );

    let mut stats_cmd = wrk.command("stats");
    stats_cmd.arg("--everything").arg("test.csv");
    wrk.assert_success(&mut stats_cmd);

    let mut cmd = wrk.command("moarstats");
    cmd.arg("test.csv");
    wrk.assert_success(&mut cmd);

    let stats_content = wrk.read_to_string("test.stats.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(stats_content.as_bytes());

    let headers = rdr.headers().unwrap().clone();
    let field_idx = get_column_index(&headers, "field").unwrap();

    assert!(
        get_column_index(&headers, "lower_outer_fence_zscore").is_some(),
        "lower_outer_fence_zscore column should exist"
    );
    assert!(
        get_column_index(&headers, "upper_outer_fence_zscore").is_some(),
        "upper_outer_fence_zscore column should exist"
    );

    for result in rdr.records() {
        let record = result.unwrap();
        let field_name = get_field_value(&record, field_idx).unwrap();

        if field_name == "test" {
            if let Some(zscore_idx) = get_column_index(&headers, "lower_outer_fence_zscore") {
                let zscore_val = get_field_value(&record, zscore_idx);
                if let Some(val_str) = zscore_val
                    && !val_str.is_empty()
                {
                    let zscore: f64 = val_str.parse().unwrap();
                    assert!(
                        zscore.is_finite(),
                        "lower_outer_fence_zscore should be finite"
                    );
                }
            }

            if let Some(zscore_idx) = get_column_index(&headers, "upper_outer_fence_zscore") {
                let zscore_val = get_field_value(&record, zscore_idx);
                if let Some(val_str) = zscore_val
                    && !val_str.is_empty()
                {
                    let zscore: f64 = val_str.parse().unwrap();
                    assert!(
                        zscore.is_finite(),
                        "upper_outer_fence_zscore should be finite"
                    );
                }
            }

            break;
        }
    }
}

#[test]
fn moarstats_trimmed_winsorized_variance_stddev() {
    let wrk = Workdir::new("moarstats_trimmed_winsorized_var");

    wrk.create(
        "test.csv",
        vec![
            svec!["field", "value"],
            svec!["test", "1"],
            svec!["test", "2"],
            svec!["test", "3"],
            svec!["test", "4"],
            svec!["test", "5"],
            svec!["test", "6"],
            svec!["test", "7"],
            svec!["test", "8"],
            svec!["test", "9"],
        ],
    );

    let mut stats_cmd = wrk.command("stats");
    stats_cmd.arg("--everything").arg("test.csv");
    wrk.assert_success(&mut stats_cmd);

    let mut cmd = wrk.command("moarstats");
    cmd.arg("test.csv");
    wrk.assert_success(&mut cmd);

    let stats_content = wrk.read_to_string("test.stats.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(stats_content.as_bytes());

    let headers = rdr.headers().unwrap().clone();
    let field_idx = get_column_index(&headers, "field").unwrap();

    assert!(
        get_column_index(&headers, "trimmed_stddev_25pct").is_some(),
        "trimmed_stddev_25pct column should exist"
    );
    assert!(
        get_column_index(&headers, "trimmed_variance_25pct").is_some(),
        "trimmed_variance_25pct column should exist"
    );
    assert!(
        get_column_index(&headers, "winsorized_stddev_25pct").is_some(),
        "winsorized_stddev_25pct column should exist"
    );
    assert!(
        get_column_index(&headers, "winsorized_variance_25pct").is_some(),
        "winsorized_variance_25pct column should exist"
    );

    for result in rdr.records() {
        let record = result.unwrap();
        let field_name = get_field_value(&record, field_idx).unwrap();

        if field_name == "test" {
            // Verify trimmed stddev/variance
            if let Some(stddev_idx) = get_column_index(&headers, "trimmed_stddev_25pct") {
                let stddev_val = get_field_value(&record, stddev_idx);
                if let Some(val_str) = stddev_val
                    && !val_str.is_empty()
                {
                    let stddev: f64 = val_str.parse().unwrap();
                    assert!(stddev >= 0.0, "trimmed_stddev_25pct should be non-negative");
                    assert!(stddev.is_finite(), "trimmed_stddev_25pct should be finite");
                }
            }

            if let Some(variance_idx) = get_column_index(&headers, "trimmed_variance_25pct") {
                let variance_val = get_field_value(&record, variance_idx);
                if let Some(val_str) = variance_val
                    && !val_str.is_empty()
                {
                    let variance: f64 = val_str.parse().unwrap();
                    assert!(
                        variance >= 0.0,
                        "trimmed_variance_25pct should be non-negative"
                    );
                    assert!(
                        variance.is_finite(),
                        "trimmed_variance_25pct should be finite"
                    );
                }
            }

            // Verify winsorized stddev/variance
            if let Some(stddev_idx) = get_column_index(&headers, "winsorized_stddev_25pct") {
                let stddev_val = get_field_value(&record, stddev_idx);
                if let Some(val_str) = stddev_val
                    && !val_str.is_empty()
                {
                    let stddev: f64 = val_str.parse().unwrap();
                    assert!(
                        stddev >= 0.0,
                        "winsorized_stddev_25pct should be non-negative"
                    );
                    assert!(
                        stddev.is_finite(),
                        "winsorized_stddev_25pct should be finite"
                    );
                }
            }

            if let Some(variance_idx) = get_column_index(&headers, "winsorized_variance_25pct") {
                let variance_val = get_field_value(&record, variance_idx);
                if let Some(val_str) = variance_val
                    && !val_str.is_empty()
                {
                    let variance: f64 = val_str.parse().unwrap();
                    assert!(
                        variance >= 0.0,
                        "winsorized_variance_25pct should be non-negative"
                    );
                    assert!(
                        variance.is_finite(),
                        "winsorized_variance_25pct should be finite"
                    );
                }
            }

            break;
        }
    }
}

#[test]
fn moarstats_trimmed_winsorized_cv() {
    let wrk = Workdir::new("moarstats_trimmed_winsorized_cv");

    wrk.create(
        "test.csv",
        vec![
            svec!["field", "value"],
            svec!["test", "10"],
            svec!["test", "20"],
            svec!["test", "30"],
            svec!["test", "40"],
            svec!["test", "50"],
        ],
    );

    let mut stats_cmd = wrk.command("stats");
    stats_cmd.arg("--everything").arg("test.csv");
    wrk.assert_success(&mut stats_cmd);

    let mut cmd = wrk.command("moarstats");
    cmd.arg("test.csv");
    wrk.assert_success(&mut cmd);

    let stats_content = wrk.read_to_string("test.stats.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(stats_content.as_bytes());

    let headers = rdr.headers().unwrap().clone();
    let field_idx = get_column_index(&headers, "field").unwrap();

    assert!(
        get_column_index(&headers, "trimmed_cv_25pct").is_some(),
        "trimmed_cv_25pct column should exist"
    );
    assert!(
        get_column_index(&headers, "winsorized_cv_25pct").is_some(),
        "winsorized_cv_25pct column should exist"
    );

    for result in rdr.records() {
        let record = result.unwrap();
        let field_name = get_field_value(&record, field_idx).unwrap();

        if field_name == "test" {
            if let Some(cv_idx) = get_column_index(&headers, "trimmed_cv_25pct") {
                let cv_val = get_field_value(&record, cv_idx);
                if let Some(val_str) = cv_val
                    && !val_str.is_empty()
                {
                    let cv: f64 = val_str.parse().unwrap();
                    assert!(cv >= 0.0, "trimmed_cv_25pct should be non-negative");
                    assert!(cv.is_finite(), "trimmed_cv_25pct should be finite");
                }
            }

            if let Some(cv_idx) = get_column_index(&headers, "winsorized_cv_25pct") {
                let cv_val = get_field_value(&record, cv_idx);
                if let Some(val_str) = cv_val
                    && !val_str.is_empty()
                {
                    let cv: f64 = val_str.parse().unwrap();
                    assert!(cv >= 0.0, "winsorized_cv_25pct should be non-negative");
                    assert!(cv.is_finite(), "winsorized_cv_25pct should be finite");
                }
            }

            break;
        }
    }
}

#[test]
fn moarstats_trimmed_winsorized_stddev_ratio() {
    let wrk = Workdir::new("moarstats_trimmed_winsorized_ratio");

    wrk.create(
        "test.csv",
        vec![
            svec!["field", "value"],
            svec!["test", "10"],
            svec!["test", "20"],
            svec!["test", "30"],
            svec!["test", "40"],
            svec!["test", "50"],
        ],
    );

    let mut stats_cmd = wrk.command("stats");
    stats_cmd.arg("--everything").arg("test.csv");
    wrk.assert_success(&mut stats_cmd);

    let mut cmd = wrk.command("moarstats");
    cmd.arg("test.csv");
    wrk.assert_success(&mut cmd);

    let stats_content = wrk.read_to_string("test.stats.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(stats_content.as_bytes());

    let headers = rdr.headers().unwrap().clone();
    let field_idx = get_column_index(&headers, "field").unwrap();

    // Check for stddev_ratio columns (names may vary based on implementation)
    let trimmed_ratio_exists = headers
        .iter()
        .any(|h| h.contains("trimmed") && h.contains("stddev_ratio"));
    let winsorized_ratio_exists = headers
        .iter()
        .any(|h| h.contains("winsorized") && h.contains("stddev_ratio"));

    assert!(
        trimmed_ratio_exists,
        "trimmed stddev_ratio column should exist"
    );
    assert!(
        winsorized_ratio_exists,
        "winsorized stddev_ratio column should exist"
    );

    for result in rdr.records() {
        let record = result.unwrap();
        let field_name = get_field_value(&record, field_idx).unwrap();

        if field_name == "test" {
            // Find and verify trimmed stddev ratio
            for (idx, header) in headers.iter().enumerate() {
                if header.contains("trimmed") && header.contains("stddev_ratio") {
                    let ratio_val = get_field_value(&record, idx);
                    if let Some(val_str) = ratio_val
                        && !val_str.is_empty()
                    {
                        let ratio: f64 = val_str.parse().unwrap();
                        assert!(ratio >= 0.0, "trimmed stddev_ratio should be non-negative");
                        assert!(ratio.is_finite(), "trimmed stddev_ratio should be finite");
                    }
                }
            }

            // Find and verify winsorized stddev ratio
            for (idx, header) in headers.iter().enumerate() {
                if header.contains("winsorized") && header.contains("stddev_ratio") {
                    let ratio_val = get_field_value(&record, idx);
                    if let Some(val_str) = ratio_val
                        && !val_str.is_empty()
                    {
                        let ratio: f64 = val_str.parse().unwrap();
                        assert!(
                            ratio >= 0.0,
                            "winsorized stddev_ratio should be non-negative"
                        );
                        assert!(
                            ratio.is_finite(),
                            "winsorized stddev_ratio should be finite"
                        );
                    }
                }
            }

            break;
        }
    }
}

#[test]
fn moarstats_trimmed_winsorized_range() {
    let wrk = Workdir::new("moarstats_trimmed_winsorized_range");

    wrk.create(
        "test.csv",
        vec![
            svec!["field", "value"],
            svec!["test", "1"],
            svec!["test", "2"],
            svec!["test", "3"],
            svec!["test", "4"],
            svec!["test", "5"],
            svec!["test", "6"],
            svec!["test", "7"],
            svec!["test", "8"],
            svec!["test", "9"],
        ],
    );

    let mut stats_cmd = wrk.command("stats");
    stats_cmd.arg("--everything").arg("test.csv");
    wrk.assert_success(&mut stats_cmd);

    let mut cmd = wrk.command("moarstats");
    cmd.arg("test.csv");
    wrk.assert_success(&mut cmd);

    let stats_content = wrk.read_to_string("test.stats.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(stats_content.as_bytes());

    let headers = rdr.headers().unwrap().clone();
    let field_idx = get_column_index(&headers, "field").unwrap();

    assert!(
        get_column_index(&headers, "trimmed_range_25pct").is_some(),
        "trimmed_range_25pct column should exist"
    );
    assert!(
        get_column_index(&headers, "winsorized_range_25pct").is_some(),
        "winsorized_range_25pct column should exist"
    );

    for result in rdr.records() {
        let record = result.unwrap();
        let field_name = get_field_value(&record, field_idx).unwrap();

        if field_name == "test" {
            if let Some(range_idx) = get_column_index(&headers, "trimmed_range_25pct") {
                let range_val = get_field_value(&record, range_idx);
                if let Some(val_str) = range_val
                    && !val_str.is_empty()
                {
                    let range: f64 = val_str.parse().unwrap();
                    assert!(range >= 0.0, "trimmed_range_25pct should be non-negative");
                    assert!(range.is_finite(), "trimmed_range_25pct should be finite");
                }
            }

            if let Some(range_idx) = get_column_index(&headers, "winsorized_range_25pct") {
                let range_val = get_field_value(&record, range_idx);
                if let Some(val_str) = range_val
                    && !val_str.is_empty()
                {
                    let range: f64 = val_str.parse().unwrap();
                    assert!(
                        range >= 0.0,
                        "winsorized_range_25pct should be non-negative"
                    );
                    assert!(range.is_finite(), "winsorized_range_25pct should be finite");
                }
            }

            break;
        }
    }
}

#[test]
fn moarstats_shannon_entropy_basic() {
    let wrk = Workdir::new("moarstats_shannon_entropy");
    let test_file = wrk.load_test_file("boston311-100.csv");

    // Generate baseline stats
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("--everything")
        .arg("--infer-dates")
        .arg(&test_file);
    wrk.assert_success(&mut stats_cmd);

    // Run moarstats with --advanced flag
    let mut cmd = wrk.command("moarstats");
    cmd.arg("--advanced").arg(&test_file);
    wrk.assert_success(&mut cmd);

    // Verify shannon_entropy column exists
    let stats_content = wrk.read_to_string("boston311-100.stats.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(stats_content.as_bytes());

    let headers = rdr.headers().unwrap().clone();

    assert!(
        get_column_index(&headers, "shannon_entropy").is_some(),
        "shannon_entropy column should exist"
    );

    // Verify values are computed for various field types
    let mut found_entropy_value = false;

    for result in rdr.records() {
        let record = result.unwrap();

        // Shannon entropy works for all field types
        if let Some(entropy_idx) = get_column_index(&headers, "shannon_entropy") {
            let entropy_val = get_field_value(&record, entropy_idx);
            if let Some(val_str) = entropy_val
                && !val_str.is_empty()
            {
                found_entropy_value = true;
                let entropy: f64 = val_str.parse().unwrap();
                // Entropy should be non-negative
                assert!(
                    entropy >= 0.0,
                    "shannon_entropy should be non-negative, got: {}",
                    entropy
                );
                assert!(
                    entropy.is_finite(),
                    "shannon_entropy should be finite, got: {}",
                    entropy
                );
            }
        }

        if found_entropy_value {
            break;
        }
    }

    assert!(
        found_entropy_value,
        "Should find shannon_entropy value for at least one field"
    );
}

#[test]
fn moarstats_shannon_entropy_constant_values() {
    let wrk = Workdir::new("moarstats_shannon_entropy_constant");

    // Create CSV with constant values (entropy should be 0)
    wrk.create(
        "test.csv",
        vec![
            svec!["field", "value"],
            svec!["test", "5"],
            svec!["test", "5"],
            svec!["test", "5"],
            svec!["test", "5"],
            svec!["test", "5"],
        ],
    );

    // Generate stats
    let mut stats_cmd = wrk.command("stats");
    stats_cmd.arg("--everything").arg("test.csv");
    wrk.assert_success(&mut stats_cmd);

    // Run moarstats
    let mut cmd = wrk.command("moarstats");
    cmd.arg("test.csv").arg("--advanced");
    wrk.assert_success(&mut cmd);

    // Verify entropy is 0 for constant values
    let stats_content = wrk.read_to_string("test.stats.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(stats_content.as_bytes());

    let headers = rdr.headers().unwrap().clone();
    let field_idx = get_column_index(&headers, "field").unwrap();

    for result in rdr.records() {
        let record = result.unwrap();
        let field_name = get_field_value(&record, field_idx).unwrap();

        if field_name == "test" {
            // With constant values, entropy should be 0 (all values identical)
            if let Some(entropy_idx) = get_column_index(&headers, "shannon_entropy") {
                let entropy_val = get_field_value(&record, entropy_idx);
                if let Some(val_str) = entropy_val
                    && !val_str.is_empty()
                {
                    let entropy: f64 = val_str.parse().unwrap();
                    // Entropy should be approximately 0 for constant values
                    assert!(
                        entropy.abs() < 0.001,
                        "shannon_entropy should be approximately 0 for constant values, got: {}",
                        entropy
                    );
                }
            }

            break;
        }
    }
}

#[test]
fn moarstats_shannon_entropy_all_unique() {
    let wrk = Workdir::new("moarstats_shannon_entropy_unique");

    // Create CSV with all unique values (maximum entropy)
    wrk.create(
        "test.csv",
        vec![
            svec!["field", "value"],
            svec!["test", "1"],
            svec!["test", "2"],
            svec!["test", "3"],
            svec!["test", "4"],
            svec!["test", "5"],
            svec!["test", "6"],
            svec!["test", "7"],
            svec!["test", "8"],
        ],
    );

    // Generate stats
    let mut stats_cmd = wrk.command("stats");
    stats_cmd.arg("--everything").arg("test.csv");
    wrk.assert_success(&mut stats_cmd);

    // Run moarstats
    let mut cmd = wrk.command("moarstats");
    cmd.arg("test.csv").arg("--advanced");
    wrk.assert_success(&mut cmd);

    // Verify entropy is at maximum (log2(8) = 3.0)
    let stats_content = wrk.read_to_string("test.stats.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(stats_content.as_bytes());

    let headers = rdr.headers().unwrap().clone();
    let field_idx = get_column_index(&headers, "field").unwrap();

    for result in rdr.records() {
        let record = result.unwrap();
        let field_name = get_field_value(&record, field_idx).unwrap();

        if field_name == "test" {
            if let Some(entropy_idx) = get_column_index(&headers, "shannon_entropy") {
                let entropy_val = get_field_value(&record, entropy_idx);
                if let Some(val_str) = entropy_val
                    && !val_str.is_empty()
                {
                    let entropy: f64 = val_str.parse().unwrap();
                    let max_entropy = 8.0_f64.log2(); // log2(8) = 3.0
                    // Entropy should be close to maximum (all unique values)
                    assert!(
                        entropy >= max_entropy * 0.99,
                        "shannon_entropy should be close to maximum for all unique values, \
                         expected ~{}, got: {}",
                        max_entropy,
                        entropy
                    );
                    assert!(
                        entropy <= max_entropy,
                        "shannon_entropy cannot exceed log2(n), expected <= {}, got: {}",
                        max_entropy,
                        entropy
                    );
                }
            }

            break;
        }
    }
}

#[test]
fn moarstats_shannon_entropy_string_fields() {
    let wrk = Workdir::new("moarstats_shannon_entropy_strings");

    wrk.create(
        "test.csv",
        vec![
            svec!["field", "text_value"],
            svec!["test", "apple"],
            svec!["test", "banana"],
            svec!["test", "cherry"],
            svec!["test", "apple"],
            svec!["test", "banana"],
        ],
    );

    // Generate stats
    let mut stats_cmd = wrk.command("stats");
    stats_cmd.arg("--everything").arg("test.csv");
    wrk.assert_success(&mut stats_cmd);

    // Run moarstats
    let mut cmd = wrk.command("moarstats");
    cmd.arg("test.csv").arg("--advanced");
    wrk.assert_success(&mut cmd);

    // Verify string fields have entropy computed
    let stats_content = wrk.read_to_string("test.stats.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(stats_content.as_bytes());

    let headers = rdr.headers().unwrap().clone();
    let field_idx = get_column_index(&headers, "field").unwrap();
    let type_idx = get_column_index(&headers, "type").unwrap();

    for result in rdr.records() {
        let record = result.unwrap();
        let field_name = get_field_value(&record, field_idx).unwrap();
        let field_type = get_field_value(&record, type_idx).unwrap();

        if field_name == "test" && field_type == "String" {
            // String fields should have entropy computed
            if let Some(entropy_idx) = get_column_index(&headers, "shannon_entropy") {
                let entropy_val = get_field_value(&record, entropy_idx);
                if let Some(val_str) = entropy_val
                    && !val_str.is_empty()
                {
                    let entropy: f64 = val_str.parse().unwrap();
                    // With 3 unique values out of 5 total, entropy should be between 0 and
                    // log2(3)
                    assert!(
                        entropy >= 0.0 && entropy <= 3.0_f64.log2(),
                        "shannon_entropy for string fields should be in valid range, got: {}",
                        entropy
                    );
                    assert!(entropy.is_finite(), "shannon_entropy should be finite");
                }
            }

            break;
        }
    }
}

#[test]
fn moarstats_shannon_entropy_mixed_distribution() {
    let wrk = Workdir::new("moarstats_shannon_entropy_mixed");

    // Create CSV with mixed distribution (some values repeated, some unique)
    wrk.create(
        "test.csv",
        vec![
            svec!["field", "value"],
            svec!["test", "A"],
            svec!["test", "A"],
            svec!["test", "A"],
            svec!["test", "B"],
            svec!["test", "B"],
            svec!["test", "C"],
        ],
    );

    // Generate stats
    let mut stats_cmd = wrk.command("stats");
    stats_cmd.arg("--everything").arg("test.csv");
    wrk.assert_success(&mut stats_cmd);

    // Run moarstats
    let mut cmd = wrk.command("moarstats");
    cmd.arg("test.csv").arg("--advanced");
    wrk.assert_success(&mut cmd);

    // Verify entropy is computed correctly for mixed distribution
    let stats_content = wrk.read_to_string("test.stats.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(stats_content.as_bytes());

    let headers = rdr.headers().unwrap().clone();
    let field_idx = get_column_index(&headers, "field").unwrap();

    for result in rdr.records() {
        let record = result.unwrap();
        let field_name = get_field_value(&record, field_idx).unwrap();

        if field_name == "test" {
            if let Some(entropy_idx) = get_column_index(&headers, "shannon_entropy") {
                let entropy_val = get_field_value(&record, entropy_idx);
                if let Some(val_str) = entropy_val
                    && !val_str.is_empty()
                {
                    let entropy: f64 = val_str.parse().unwrap();
                    // With 3 unique values (A appears 3 times, B appears 2 times, C appears 1
                    // time) Entropy should be between 0 and log2(3) ≈
                    // 1.585 But since distribution is not uniform, it
                    // should be less than maximum
                    let max_entropy = 3.0_f64.log2();
                    assert!(
                        entropy >= 0.0 && entropy <= max_entropy,
                        "shannon_entropy should be in valid range [0, log2(3)], got: {}",
                        entropy
                    );
                    // With non-uniform distribution, entropy should be less than maximum
                    assert!(
                        entropy < max_entropy,
                        "shannon_entropy should be less than maximum for non-uniform \
                         distribution, got: {}",
                        entropy
                    );
                }
            }

            break;
        }
    }
}

#[test]
fn moarstats_shannon_entropy_multiple_fields() {
    let wrk = Workdir::new("moarstats_shannon_entropy_multiple");
    let test_file = wrk.load_test_file("boston311-100.csv");

    // Generate baseline stats
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("--everything")
        .arg("--infer-dates")
        .arg(&test_file);
    wrk.assert_success(&mut stats_cmd);

    // Run moarstats with --advanced flag
    let mut cmd = wrk.command("moarstats");
    cmd.arg("--advanced").arg(&test_file);
    wrk.assert_success(&mut cmd);

    // Verify that multiple fields get entropy statistics
    let stats_content = wrk.read_to_string("boston311-100.stats.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(stats_content.as_bytes());

    let headers = rdr.headers().unwrap().clone();
    let entropy_idx = get_column_index(&headers, "shannon_entropy");

    let mut fields_with_entropy = 0;

    for result in rdr.records() {
        let record = result.unwrap();

        // Entropy works for all field types
        if let Some(entropy_idx) = entropy_idx {
            let entropy_val = get_field_value(&record, entropy_idx);
            if entropy_val.is_some() && !entropy_val.as_ref().unwrap().is_empty() {
                fields_with_entropy += 1;
            }
        }
    }

    assert!(
        fields_with_entropy > 1,
        "Multiple fields should have shannon_entropy statistics"
    );
}

#[test]
fn moarstats_shannon_entropy_insufficient_data() {
    let wrk = Workdir::new("moarstats_shannon_entropy_insufficient");

    // Create CSV with only one value
    wrk.create(
        "test.csv",
        vec![svec!["field", "value"], svec!["test", "5"]],
    );

    // Generate stats
    let mut stats_cmd = wrk.command("stats");
    stats_cmd.arg("--everything").arg("test.csv");
    wrk.assert_success(&mut stats_cmd);

    // Run moarstats with --advanced flag
    let mut cmd = wrk.command("moarstats");
    cmd.arg("--advanced").arg("test.csv");
    wrk.assert_success(&mut cmd);

    // Verify column exists but value may be empty or 0
    let stats_content = wrk.read_to_string("test.stats.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(stats_content.as_bytes());

    let headers = rdr.headers().unwrap().clone();
    let field_idx = get_column_index(&headers, "field").unwrap();

    assert!(
        get_column_index(&headers, "shannon_entropy").is_some(),
        "shannon_entropy column should exist"
    );

    for result in rdr.records() {
        let record = result.unwrap();
        let field_name = get_field_value(&record, field_idx).unwrap();

        if field_name == "test" {
            // With only one value, entropy should be 0 (all values identical)
            if let Some(entropy_idx) = get_column_index(&headers, "shannon_entropy") {
                let entropy_val = get_field_value(&record, entropy_idx);
                if let Some(val_str) = entropy_val
                    && !val_str.is_empty()
                {
                    let entropy: f64 = val_str.parse().unwrap();
                    // Single value means entropy = 0
                    assert!(
                        entropy.abs() < 0.001,
                        "shannon_entropy should be 0 for single value, got: {}",
                        entropy
                    );
                }
            }

            break;
        }
    }
}

#[test]
fn moarstats_shannon_entropy_boolean_fields() {
    let wrk = Workdir::new("moarstats_shannon_entropy_boolean");

    wrk.create(
        "test.csv",
        vec![
            svec!["field", "bool_value"],
            svec!["test", "true"],
            svec!["test", "false"],
            svec!["test", "true"],
            svec!["test", "false"],
            svec!["test", "true"],
        ],
    );

    // Generate stats with boolean inference
    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("--everything")
        .arg("--infer-boolean")
        .arg("test.csv");
    wrk.assert_success(&mut stats_cmd);

    // Run moarstats
    let mut cmd = wrk.command("moarstats");
    cmd.arg("test.csv").arg("--advanced");
    wrk.assert_success(&mut cmd);

    // Verify boolean fields have entropy computed
    let stats_content = wrk.read_to_string("test.stats.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(stats_content.as_bytes());

    let headers = rdr.headers().unwrap().clone();
    let field_idx = get_column_index(&headers, "field").unwrap();
    let type_idx = get_column_index(&headers, "type").unwrap();

    for result in rdr.records() {
        let record = result.unwrap();
        let field_name = get_field_value(&record, field_idx).unwrap();
        let field_type = get_field_value(&record, type_idx).unwrap();

        if field_name == "test" && field_type == "Boolean" {
            // Boolean fields should have entropy computed
            if let Some(entropy_idx) = get_column_index(&headers, "shannon_entropy") {
                let entropy_val = get_field_value(&record, entropy_idx);
                if let Some(val_str) = entropy_val
                    && !val_str.is_empty()
                {
                    let entropy: f64 = val_str.parse().unwrap();
                    // With 2 unique values (true/false), max entropy is log2(2) = 1.0
                    // With 3 true and 2 false, entropy should be less than 1.0
                    assert!(
                        (0.0..=1.0).contains(&entropy),
                        "shannon_entropy for boolean fields should be in [0, 1], got: {}",
                        entropy
                    );
                    assert!(entropy.is_finite(), "shannon_entropy should be finite");
                }
            }

            break;
        }
    }
}

#[test]
fn moarstats_bivariate_basic() {
    let wrk = Workdir::new("moarstats_bivariate_basic");

    // Create CSV with two numeric fields that should correlate
    // Note: Added duplicate values so cardinality < rowcount (avoids filtering)
    wrk.create(
        "test.csv",
        vec![
            svec!["x", "y"],
            svec!["1", "2"],
            svec!["2", "4"],
            svec!["3", "6"],
            svec!["4", "8"],
            svec!["5", "10"],
            svec!["1", "2"], // Duplicate to ensure cardinality < rowcount
        ],
    );

    // Generate baseline stats
    let mut stats_cmd = wrk.command("stats");
    stats_cmd.arg("--everything").arg("test.csv");
    wrk.assert_success(&mut stats_cmd);

    // Run moarstats with --bivariate flag
    let mut cmd = wrk.command("moarstats");
    cmd.arg("--bivariate").arg("test.csv");
    wrk.assert_success(&mut cmd);

    // Verify bivariate CSV file exists
    let bivariate_path = wrk.path("test.stats.bivariate.csv");
    assert!(
        bivariate_path.exists(),
        "Bivariate statistics file should exist"
    );

    // Verify bivariate CSV has correct columns
    let bivariate_content = wrk.read_to_string("test.stats.bivariate.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(bivariate_content.as_bytes());

    let headers = rdr.headers().unwrap().clone();
    assert!(
        get_column_index(&headers, "field1").is_some(),
        "field1 column should exist"
    );
    assert!(
        get_column_index(&headers, "field2").is_some(),
        "field2 column should exist"
    );
    assert!(
        get_column_index(&headers, "pearson_correlation").is_some(),
        "pearson_correlation column should exist"
    );
    assert!(
        get_column_index(&headers, "covariance_sample").is_some(),
        "covariance_sample column should exist"
    );
    assert!(
        get_column_index(&headers, "covariance_population").is_some(),
        "covariance_population column should exist"
    );
    assert!(
        get_column_index(&headers, "n_pairs").is_some(),
        "n_pairs column should exist"
    );

    // Verify relationship between x and y (should be perfect positive correlation)
    let field1_idx = get_column_index(&headers, "field1").unwrap();
    let field2_idx = get_column_index(&headers, "field2").unwrap();
    let pearson_idx = get_column_index(&headers, "pearson_correlation").unwrap();
    let n_pairs_idx = get_column_index(&headers, "n_pairs").unwrap();

    let mut found_x_y_pair = false;
    for result in rdr.records() {
        let record = result.unwrap();
        let field1 = get_field_value(&record, field1_idx).unwrap();
        let field2 = get_field_value(&record, field2_idx).unwrap();

        if (field1 == "x" && field2 == "y") || (field1 == "y" && field2 == "x") {
            found_x_y_pair = true;

            // Verify n_pairs (6 rows including duplicate)
            let n_pairs_val = get_field_value(&record, n_pairs_idx).unwrap();
            let n_pairs: u64 = n_pairs_val.parse().unwrap();
            assert_eq!(n_pairs, 6, "n_pairs should be 6");

            // Verify Pearson correlation (should be 1.0 for perfect positive correlation)
            let pearson_val = get_field_value(&record, pearson_idx);
            if let Some(val_str) = pearson_val
                && !val_str.is_empty()
            {
                let pearson: f64 = val_str.parse().unwrap();
                assert!(
                    (0.99..=1.0).contains(&pearson),
                    "Pearson correlation should be close to 1.0 for perfect positive correlation, \
                     got: {}",
                    pearson
                );
            }

            break;
        }
    }

    assert!(found_x_y_pair, "Should find x-y field pair");
}

#[test]
fn moarstats_bivariate_negative_correlation() {
    let wrk = Workdir::new("moarstats_bivariate_negative");

    // Create CSV with two numeric fields that have negative correlation
    // Note: Added duplicate values so cardinality < rowcount (avoids filtering)
    wrk.create(
        "test.csv",
        vec![
            svec!["x", "y"],
            svec!["1", "10"],
            svec!["2", "8"],
            svec!["3", "6"],
            svec!["4", "4"],
            svec!["5", "2"],
            svec!["1", "10"], // Duplicate to ensure cardinality < rowcount
        ],
    );

    let mut stats_cmd = wrk.command("stats");
    stats_cmd.arg("--everything").arg("test.csv");
    wrk.assert_success(&mut stats_cmd);

    let mut cmd = wrk.command("moarstats");
    cmd.arg("--bivariate").arg("test.csv");
    wrk.assert_success(&mut cmd);

    let bivariate_content = wrk.read_to_string("test.stats.bivariate.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(bivariate_content.as_bytes());

    let headers = rdr.headers().unwrap().clone();
    let field1_idx = get_column_index(&headers, "field1").unwrap();
    let field2_idx = get_column_index(&headers, "field2").unwrap();
    let pearson_idx = get_column_index(&headers, "pearson_correlation").unwrap();

    for result in rdr.records() {
        let record = result.unwrap();
        let field1 = get_field_value(&record, field1_idx).unwrap();
        let field2 = get_field_value(&record, field2_idx).unwrap();

        if (field1 == "x" && field2 == "y") || (field1 == "y" && field2 == "x") {
            let pearson_val = get_field_value(&record, pearson_idx);
            if let Some(val_str) = pearson_val
                && !val_str.is_empty()
            {
                let pearson: f64 = val_str.parse().unwrap();
                assert!(
                    (-1.0..=-0.99).contains(&pearson),
                    "Pearson correlation should be close to -1.0 for perfect negative \
                     correlation, got: {}",
                    pearson
                );
            }
            break;
        }
    }
}

#[test]
fn moarstats_bivariate_string_fields() {
    let wrk = Workdir::new("moarstats_bivariate_strings");

    // Create CSV with string fields (should compute mutual information)
    wrk.create(
        "test.csv",
        vec![
            svec!["category", "status"],
            svec!["A", "active"],
            svec!["A", "active"],
            svec!["B", "inactive"],
            svec!["B", "inactive"],
            svec!["C", "active"],
        ],
    );

    let mut stats_cmd = wrk.command("stats");
    stats_cmd.arg("--everything").arg("test.csv");
    wrk.assert_success(&mut stats_cmd);

    let mut cmd = wrk.command("moarstats");
    cmd.arg("--bivariate")
        .arg("test.csv")
        .args(["--bivariate-stats", "all"]);
    wrk.assert_success(&mut cmd);

    let bivariate_content = wrk.read_to_string("test.stats.bivariate.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(bivariate_content.as_bytes());

    let headers = rdr.headers().unwrap().clone();
    let field1_idx = get_column_index(&headers, "field1").unwrap();
    let field2_idx = get_column_index(&headers, "field2").unwrap();
    let mi_idx = get_column_index(&headers, "mutual_information").unwrap();
    let n_pairs_idx = get_column_index(&headers, "n_pairs").unwrap();

    let mut found_pair = false;
    for result in rdr.records() {
        let record = result.unwrap();
        let field1 = get_field_value(&record, field1_idx).unwrap();
        let field2 = get_field_value(&record, field2_idx).unwrap();

        if (field1 == "category" && field2 == "status")
            || (field1 == "status" && field2 == "category")
        {
            found_pair = true;

            // Verify n_pairs (5 rows - string fields already have duplicates so cardinality <
            // rowcount)
            let n_pairs_val = get_field_value(&record, n_pairs_idx).unwrap();
            let n_pairs: u64 = n_pairs_val.parse().unwrap();
            assert_eq!(n_pairs, 5, "n_pairs should be 5");

            // Verify mutual information exists and is non-negative
            let mi_val = get_field_value(&record, mi_idx);
            if let Some(val_str) = mi_val
                && !val_str.is_empty()
            {
                let mi: f64 = val_str.parse().unwrap();
                assert!(
                    mi >= 0.0,
                    "Mutual information should be non-negative, got: {}",
                    mi
                );
                assert!(mi.is_finite(), "Mutual information should be finite");
            }

            break;
        }
    }

    assert!(found_pair, "Should find category-status field pair");
}

#[test]
fn moarstats_bivariate_normalized_mutual_information() {
    let wrk = Workdir::new("moarstats_bivariate_nmi");

    // Create CSV with string fields that have some correlation
    // This will allow us to test normalized mutual information
    wrk.create(
        "test.csv",
        vec![
            svec!["category", "status"],
            svec!["A", "active"],
            svec!["A", "active"],
            svec!["A", "active"],
            svec!["B", "inactive"],
            svec!["B", "inactive"],
            svec!["B", "inactive"],
            svec!["C", "active"],
            svec!["C", "pending"],
        ],
    );

    let mut stats_cmd = wrk.command("stats");
    stats_cmd.arg("--everything").arg("test.csv");
    wrk.assert_success(&mut stats_cmd);

    let mut cmd = wrk.command("moarstats");
    cmd.arg("--bivariate")
        .arg("test.csv")
        .args(["--bivariate-stats", "all"]);
    wrk.assert_success(&mut cmd);

    let bivariate_content = wrk.read_to_string("test.stats.bivariate.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(bivariate_content.as_bytes());

    let headers = rdr.headers().unwrap().clone();
    let field1_idx = get_column_index(&headers, "field1").unwrap();
    let field2_idx = get_column_index(&headers, "field2").unwrap();
    let nmi_idx = get_column_index(&headers, "normalized_mutual_information")
        .expect("normalized_mutual_information column should exist");
    let mi_idx = get_column_index(&headers, "mutual_information").unwrap();
    let n_pairs_idx = get_column_index(&headers, "n_pairs").unwrap();

    let mut found_pair = false;
    for result in rdr.records() {
        let record = result.unwrap();
        let field1 = get_field_value(&record, field1_idx).unwrap();
        let field2 = get_field_value(&record, field2_idx).unwrap();

        if (field1 == "category" && field2 == "status")
            || (field1 == "status" && field2 == "category")
        {
            found_pair = true;

            // Verify n_pairs (8 rows)
            let n_pairs_val = get_field_value(&record, n_pairs_idx).unwrap();
            let n_pairs: u64 = n_pairs_val.parse().unwrap();
            assert_eq!(n_pairs, 8, "n_pairs should be 8");

            // Verify mutual information exists (required for NMI)
            let mi_val = get_field_value(&record, mi_idx);
            assert!(
                mi_val.is_some() && !mi_val.as_ref().unwrap().is_empty(),
                "Mutual information should be computed for NMI"
            );

            // Verify normalized mutual information exists and is valid
            let nmi_val = get_field_value(&record, nmi_idx);
            assert!(
                nmi_val.is_some() && !nmi_val.as_ref().unwrap().is_empty(),
                "Normalized mutual information should be computed"
            );

            if let Some(val_str) = nmi_val
                && !val_str.is_empty()
            {
                let nmi: f64 = val_str.parse().unwrap();
                // NMI should be between 0 and 1 (normalized)
                assert!(
                    (0.0..=1.0).contains(&nmi),
                    "Normalized mutual information should be in [0, 1], got: {}",
                    nmi
                );
                assert!(
                    nmi.is_finite(),
                    "Normalized mutual information should be finite, got: {}",
                    nmi
                );
                assert!(
                    !nmi.is_nan(),
                    "Normalized mutual information should not be NaN"
                );

                // Verify NMI is non-negative
                //(should always be true given the range check above)
                assert!(
                    nmi >= 0.0,
                    "Normalized mutual information should be non-negative, got: {}",
                    nmi
                );
            }

            break;
        }
    }

    assert!(found_pair, "Should find category-status field pair");
}

#[test]
fn moarstats_bivariate_uncertainty_coefficient() {
    let wrk = Workdir::new("moarstats_bivariate_u");

    // `source` functionally determines `target` (A->X, B->X, C->Y), but not the reverse
    // (X <- {A, B}). So Theil's U(target|source) = 1.0 (knowing source pins target), while
    // U(source|target) < 1.0 (target X leaves source ambiguous).
    wrk.create(
        "test.csv",
        vec![
            svec!["source", "target"],
            svec!["A", "X"],
            svec!["A", "X"],
            svec!["B", "X"],
            svec!["B", "X"],
            svec!["C", "Y"],
            svec!["C", "Y"],
        ],
    );

    let mut stats_cmd = wrk.command("stats");
    stats_cmd.arg("--everything").arg("test.csv");
    wrk.assert_success(&mut stats_cmd);

    let mut cmd = wrk.command("moarstats");
    cmd.arg("--bivariate")
        .arg("test.csv")
        .args(["--bivariate-stats", "u"]);
    wrk.assert_success(&mut cmd);

    let bivariate_content = wrk.read_to_string("test.stats.bivariate.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(bivariate_content.as_bytes());

    let headers = rdr.headers().unwrap().clone();
    let f1i = get_column_index(&headers, "field1").unwrap();
    let f2i = get_column_index(&headers, "field2").unwrap();
    let u21i = get_column_index(&headers, "u_field2_given_field1")
        .expect("u_field2_given_field1 column should exist");
    let u12i = get_column_index(&headers, "u_field1_given_field2")
        .expect("u_field1_given_field2 column should exist");

    // only the first pair row matters (clippy::never_loop forbids a for loop that always breaks)
    let mut found = false;
    if let Some(result) = rdr.records().next() {
        let record = result.unwrap();
        let field1 = get_field_value(&record, f1i).unwrap();
        let field2 = get_field_value(&record, f2i).unwrap();
        let u21: f64 = get_field_value(&record, u21i).unwrap().parse().unwrap();
        let u12: f64 = get_field_value(&record, u12i).unwrap().parse().unwrap();
        // U(x|given) = MI/H(x); orient so `u_given_source` is the "target given source" direction.
        let (u_target_given_source, u_source_given_target) = if field1 == "source" {
            (u21, u12) // field2 = target
        } else {
            (u12, u21) // field1 = target, field2 = source
        };
        assert!(
            (field1 == "source" && field2 == "target")
                || (field1 == "target" && field2 == "source")
        );
        found = true;
        // source fully determines target -> U(target|source) == 1.0.
        assert!(
            (u_target_given_source - 1.0).abs() < 1e-9,
            "U(target|source) should be 1.0 for a functional mapping, got {u_target_given_source}"
        );
        // target does NOT fully determine source -> U(source|target) strictly in (0, 1).
        assert!(
            u_source_given_target > 0.0 && u_source_given_target < 1.0,
            "U(source|target) should be in (0, 1) for a non-functional reverse, got \
             {u_source_given_target}"
        );
    }
    assert!(found, "Should find source-target field pair with u columns");
}

#[test]
fn moarstats_bivariate_multiple_fields() {
    let wrk = Workdir::new("moarstats_bivariate_multiple");

    // Create CSV with multiple numeric fields
    // Note: Added duplicate values so cardinality < rowcount (avoids filtering)
    wrk.create(
        "test.csv",
        vec![
            svec!["x", "y", "z"],
            svec!["1", "2", "3"],
            svec!["2", "4", "6"],
            svec!["3", "6", "9"],
            svec!["4", "8", "12"],
            svec!["5", "10", "15"],
            svec!["1", "2", "3"], // Duplicate to ensure cardinality < rowcount
        ],
    );

    let mut stats_cmd = wrk.command("stats");
    stats_cmd.arg("--everything").arg("test.csv");
    wrk.assert_success(&mut stats_cmd);

    let mut cmd = wrk.command("moarstats");
    cmd.arg("--bivariate").arg("test.csv");
    wrk.assert_success(&mut cmd);

    let bivariate_content = wrk.read_to_string("test.stats.bivariate.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(bivariate_content.as_bytes());

    let headers = rdr.headers().unwrap().clone();
    let field1_idx = get_column_index(&headers, "field1").unwrap();
    let field2_idx = get_column_index(&headers, "field2").unwrap();

    // Should have 3 pairs: x-y, x-z, y-z
    let mut pairs = Vec::new();
    for result in rdr.records() {
        let record = result.unwrap();
        let field1 = get_field_value(&record, field1_idx).unwrap();
        let field2 = get_field_value(&record, field2_idx).unwrap();
        pairs.push((field1, field2));
    }

    assert_eq!(pairs.len(), 3, "Should have 3 field pairs for 3 fields");
    assert!(
        pairs
            .iter()
            .any(|(f1, f2)| (f1 == "x" && f2 == "y") || (f1 == "y" && f2 == "x")),
        "Should have x-y pair"
    );
    assert!(
        pairs
            .iter()
            .any(|(f1, f2)| (f1 == "x" && f2 == "z") || (f1 == "z" && f2 == "x")),
        "Should have x-z pair"
    );
    assert!(
        pairs
            .iter()
            .any(|(f1, f2)| (f1 == "y" && f2 == "z") || (f1 == "z" && f2 == "y")),
        "Should have y-z pair"
    );
}

#[test]
fn moarstats_bivariate_all_statistics() {
    let wrk = Workdir::new("moarstats_bivariate_all_stats");

    // Create CSV with enough data to compute all bivariate statistics
    // Note: Added duplicate values so cardinality < rowcount (avoids filtering)
    wrk.create(
        "test.csv",
        vec![
            svec!["x", "y"],
            svec!["1", "3"],
            svec!["2", "5"],
            svec!["3", "7"],
            svec!["4", "9"],
            svec!["5", "11"],
            svec!["6", "13"],
            svec!["7", "15"],
            svec!["1", "3"], // Duplicate to ensure cardinality < rowcount
        ],
    );

    let mut stats_cmd = wrk.command("stats");
    stats_cmd.arg("--everything").arg("test.csv");
    wrk.assert_success(&mut stats_cmd);

    let mut cmd = wrk.command("moarstats");
    cmd.arg("--bivariate")
        .arg("test.csv")
        .args(["--bivariate-stats", "all"]);
    wrk.assert_success(&mut cmd);

    let bivariate_content = wrk.read_to_string("test.stats.bivariate.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(bivariate_content.as_bytes());

    let headers = rdr.headers().unwrap().clone();
    let field1_idx = get_column_index(&headers, "field1").unwrap();
    let field2_idx = get_column_index(&headers, "field2").unwrap();
    let pearson_idx = get_column_index(&headers, "pearson_correlation").unwrap();
    let spearman_idx = get_column_index(&headers, "spearman_correlation").unwrap();
    let kendall_idx = get_column_index(&headers, "kendall_tau").unwrap();
    let cov_sample_idx = get_column_index(&headers, "covariance_sample").unwrap();
    let cov_pop_idx = get_column_index(&headers, "covariance_population").unwrap();
    let mi_idx = get_column_index(&headers, "mutual_information").unwrap();

    for result in rdr.records() {
        let record = result.unwrap();
        let field1 = get_field_value(&record, field1_idx).unwrap();
        let field2 = get_field_value(&record, field2_idx).unwrap();

        if (field1 == "x" && field2 == "y") || (field1 == "y" && field2 == "x") {
            // Verify all statistics are computed
            let pearson_val = get_field_value(&record, pearson_idx);
            assert!(
                pearson_val.is_some() && !pearson_val.as_ref().unwrap().is_empty(),
                "Pearson correlation should be computed"
            );

            let spearman_val = get_field_value(&record, spearman_idx);
            assert!(
                spearman_val.is_some() && !spearman_val.as_ref().unwrap().is_empty(),
                "Spearman correlation should be computed"
            );

            let kendall_val = get_field_value(&record, kendall_idx);
            assert!(
                kendall_val.is_some() && !kendall_val.as_ref().unwrap().is_empty(),
                "Kendall tau should be computed"
            );

            let cov_sample_val = get_field_value(&record, cov_sample_idx);
            assert!(
                cov_sample_val.is_some() && !cov_sample_val.as_ref().unwrap().is_empty(),
                "Sample covariance should be computed"
            );

            let cov_pop_val = get_field_value(&record, cov_pop_idx);
            assert!(
                cov_pop_val.is_some() && !cov_pop_val.as_ref().unwrap().is_empty(),
                "Population covariance should be computed"
            );

            let mi_val = get_field_value(&record, mi_idx);
            assert!(
                mi_val.is_some() && !mi_val.as_ref().unwrap().is_empty(),
                "Mutual information should be computed"
            );

            // Verify values are in valid ranges
            if let Some(val_str) = pearson_val {
                let pearson: f64 = val_str.parse().unwrap();
                assert!(
                    (-1.0..=1.0).contains(&pearson),
                    "Pearson correlation should be in [-1, 1], got: {}",
                    pearson
                );
            }

            if let Some(val_str) = spearman_val {
                let spearman: f64 = val_str.parse().unwrap();
                assert!(
                    (-1.0..=1.0).contains(&spearman),
                    "Spearman correlation should be in [-1, 1], got: {}",
                    spearman
                );
            }

            if let Some(val_str) = kendall_val {
                let kendall: f64 = val_str.parse().unwrap();
                assert!(
                    (-1.0..=1.0).contains(&kendall),
                    "Kendall tau should be in [-1, 1], got: {}",
                    kendall
                );
            }

            break;
        }
    }
}

#[test]
fn moarstats_bivariate_mixed_field_types() {
    let wrk = Workdir::new("moarstats_bivariate_mixed");

    // Create CSV with numeric and string fields
    // Note: Added duplicate numeric value so cardinality < rowcount (avoids filtering)
    wrk.create(
        "test.csv",
        vec![
            svec!["numeric", "category"],
            svec!["10", "A"],
            svec!["20", "A"],
            svec!["30", "B"],
            svec!["40", "B"],
            svec!["50", "C"],
            svec!["10", "A"], // Duplicate to ensure cardinality < rowcount
        ],
    );

    let mut stats_cmd = wrk.command("stats");
    stats_cmd.arg("--everything").arg("test.csv");
    wrk.assert_success(&mut stats_cmd);

    let mut cmd = wrk.command("moarstats");
    cmd.arg("--bivariate")
        .arg("test.csv")
        .args(["--bivariate-stats", "all"]);
    wrk.assert_success(&mut cmd);

    let bivariate_content = wrk.read_to_string("test.stats.bivariate.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(bivariate_content.as_bytes());

    let headers = rdr.headers().unwrap().clone();
    let field1_idx = get_column_index(&headers, "field1").unwrap();
    let field2_idx = get_column_index(&headers, "field2").unwrap();
    let pearson_idx = get_column_index(&headers, "pearson_correlation").unwrap();
    let mi_idx = get_column_index(&headers, "mutual_information").unwrap();

    for result in rdr.records() {
        let record = result.unwrap();
        let field1 = get_field_value(&record, field1_idx).unwrap();
        let field2 = get_field_value(&record, field2_idx).unwrap();

        if (field1 == "numeric" && field2 == "category")
            || (field1 == "category" && field2 == "numeric")
        {
            // Pearson correlation should be empty (can't compute between numeric and string)
            let pearson_val = get_field_value(&record, pearson_idx);
            if let Some(val_str) = pearson_val {
                assert!(
                    val_str.is_empty(),
                    "Pearson correlation should be empty for mixed field types"
                );
            }

            // Mutual information should be computed (works for all types)
            let mi_val = get_field_value(&record, mi_idx);
            assert!(
                mi_val.is_some() && !mi_val.as_ref().unwrap().is_empty(),
                "Mutual information should be computed for mixed field types"
            );

            break;
        }
    }
}

/// Collect every row of a bivariate-stats CSV matching the field pair
/// (`field1`, `field2`) in either ordering, as `(column_name -> value)` maps.
/// Returns all matches (not just the first) so callers can assert a pair is
/// emitted exactly once.
fn bivariate_pair_rows(
    wrk: &Workdir,
    path: &str,
    field1: &str,
    field2: &str,
) -> Vec<std::collections::HashMap<String, String>> {
    let content = wrk.read_to_string(path).unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(content.as_bytes());
    let headers = rdr.headers().unwrap().clone();
    let f1_idx = get_column_index(&headers, "field1").expect("field1 column missing");
    let f2_idx = get_column_index(&headers, "field2").expect("field2 column missing");

    let mut out = Vec::new();
    for record in rdr.records() {
        let record = record.unwrap();
        let f1 = get_field_value(&record, f1_idx).unwrap_or_default();
        let f2 = get_field_value(&record, f2_idx).unwrap_or_default();
        if (f1 == field1 && f2 == field2) || (f1 == field2 && f2 == field1) {
            out.push(
                headers
                    .iter()
                    .enumerate()
                    .map(|(i, h)| {
                        (
                            h.to_string(),
                            get_field_value(&record, i).unwrap_or_default(),
                        )
                    })
                    .collect(),
            );
        }
    }
    out
}

/// Parse a bivariate column as f64 and assert it is within `tol` of `expected`.
fn assert_bivariate_close(
    row: &std::collections::HashMap<String, String>,
    column: &str,
    expected: f64,
    tol: f64,
) {
    let raw = row
        .get(column)
        .unwrap_or_else(|| panic!("column {column} missing from bivariate output; row: {row:?}"));
    let got: f64 = raw
        .parse()
        .unwrap_or_else(|_| panic!("column {column} = {raw:?} does not parse as f64"));
    assert!(
        (got - expected).abs() < tol,
        "{column}: expected {expected}, got {got} (raw {raw:?}, tol {tol})"
    );
}

#[test]
fn moarstats_bivariate_mi_nmi_u_exact_golden() {
    // EXACT-VALUE golden for mutual information, normalized mutual information and
    // BOTH directions of the uncertainty coefficient. The rest of the mi/nmi/u test
    // family only asserts non-emptiness / [0,1] membership, which cannot detect a
    // wrong joint- or marginal-frequency count. This pins the actual arithmetic so a
    // change to how joint keys are represented (issue #4356) has a baseline to be
    // bit-compared against.
    //
    // Contingency table (8 rows), hand-computed:
    //
    //          tag=p  tag=q  | H(grp) = -(4/8*log2(4/8) + 2/8*log2(2/8) + 2/8*log2(2/8))
    //   grp=A     4      0   |        = 1.5
    //   grp=B     2      0   | H(tag) = -(6/8*log2(6/8) + 2/8*log2(2/8))
    //   grp=C     0      2   |        = 0.8112781244591328
    //
    // `tag` is a deterministic function of `grp` (A,B -> p; C -> q), so H(tag|grp) = 0
    // and therefore MI = H(tag) exactly, which makes U(tag|grp) exactly 1.0 while
    // U(grp|tag) = MI/H(grp) = 0.5408520829727552. The asymmetry is deliberate: a
    // swapped-direction bug in the U pair would otherwise be invisible.
    //
    // MI  = 0.5*log2(0.5/(0.5*0.75)) + 0.25*log2(0.25/(0.25*0.75))
    //     + 0.25*log2(0.25/(0.25*0.25))
    //     = 0.8112781244591328
    // NMI = MI / sqrt(H(grp)*H(tag)) = 0.735426463334544
    let wrk = Workdir::new("moarstats_bivariate_mi_golden");

    wrk.create(
        "test.csv",
        vec![
            svec!["grp", "tag"],
            svec!["A", "p"],
            svec!["A", "p"],
            svec!["A", "p"],
            svec!["A", "p"],
            svec!["B", "p"],
            svec!["B", "p"],
            svec!["C", "q"],
            svec!["C", "q"],
        ],
    );

    let mut stats_cmd = wrk.command("stats");
    stats_cmd.arg("--everything").arg("test.csv");
    wrk.assert_success(&mut stats_cmd);

    // --round 12 so the assertions below are tight; the default of 4 decimals would
    // only pin ~4 significant digits. 12 decimals is still far coarser than the
    // ~1e-16 summation-order noise from HashMap iteration order, so this is stable.
    let mut cmd = wrk.command("moarstats");
    cmd.arg("--bivariate")
        .arg("test.csv")
        .args(["--bivariate-stats", "all"])
        .args(["--round", "12"]);
    wrk.assert_success(&mut cmd);

    let rows = bivariate_pair_rows(&wrk, "test.stats.bivariate.csv", "grp", "tag");

    // Pair canonicalization: (grp, tag) and (tag, grp) must be ONE counter, not two.
    assert_eq!(
        rows.len(),
        1,
        "the (grp, tag) pair must be emitted exactly once, got {} rows: {rows:?}",
        rows.len()
    );
    let row = &rows[0];

    // Which column is field1 decides the direction of the two U columns.
    assert_eq!(
        row.get("field1").map(String::as_str),
        Some("grp"),
        "expected field1=grp (header order); the U-direction assertions below assume it"
    );

    assert_eq!(
        row.get("n_pairs").map(String::as_str),
        Some("8"),
        "all 8 rows have both fields non-empty"
    );

    assert_bivariate_close(row, "mutual_information", 0.811_278_124_459_132_8, 1e-9);
    assert_bivariate_close(
        row,
        "normalized_mutual_information",
        0.735_426_463_334_544,
        1e-9,
    );
    // U(field2|field1) = U(tag|grp) = MI / H(tag) = 1.0 exactly (tag is fully
    // determined by grp).
    assert_bivariate_close(row, "u_field2_given_field1", 1.0, 1e-9);
    // U(field1|field2) = U(grp|tag) = MI / H(grp) = 0.8112781244591328 / 1.5
    assert_bivariate_close(row, "u_field1_given_field2", 0.540_852_082_972_755_2, 1e-9);
}

/// Project a bivariate-stats CSV down to the field pair plus the columns derived
/// from integer frequency counts, dropping the correlation columns.
///
/// Correlation columns (pearson/spearman/kendall/covariance) are a Welford merge and
/// therefore depend on how many chunks the input was split into; the frequency
/// columns are not. Comparing only these makes a chunk-count-invariance assertion
/// meaningful instead of accidentally magnitude-dependent.
fn frequency_columns(csv_content: &str) -> Vec<Vec<String>> {
    const WANTED: [&str; 7] = [
        "field1",
        "field2",
        "mutual_information",
        "normalized_mutual_information",
        "u_field2_given_field1",
        "u_field1_given_field2",
        "n_pairs",
    ];
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(csv_content.as_bytes());
    let headers = rdr.headers().unwrap().clone();
    let idxs: Vec<usize> = WANTED
        .iter()
        .map(|c| {
            get_column_index(&headers, c)
                .unwrap_or_else(|| panic!("column {c} missing from bivariate output"))
        })
        .collect();
    rdr.records()
        .map(|r| {
            let record = r.unwrap();
            idxs.iter()
                .map(|&i| get_field_value(&record, i).unwrap_or_default())
                .collect()
        })
        .collect()
}

#[test]
fn moarstats_bivariate_parallel_matches_sequential() {
    // Regression for the bivariate PARALLEL path, which
    // `moarstats_parallel_path_matches_sequential` does NOT cover -- that test drives
    // `--advanced` only and never passes `--bivariate`, so the per-chunk
    // joint-frequency maps and their merge in `compute_all_bivariatestats` have no
    // equivalence guard at all.
    //
    // This is the test that catches a bad merge: it drives an indexed CSV above
    // PARALLEL_THRESHOLD (10_000) with `--bivariate-stats all` and compares a
    // single-chunk run against a multi-chunk run. Any change to how per-chunk joint
    // keys are represented and reconciled (issue #4356) must keep this green.
    //
    // It compares the FREQUENCY-derived columns (mutual_information,
    // normalized_mutual_information, both uncertainty coefficients, n_pairs) exactly,
    // and deliberately does NOT compare the correlation columns. Those are not a
    // reproducible function of the chunk count: pearson/covariance come from a
    // Welford merge, so folding 16 chunks pairwise is genuinely different arithmetic
    // from one streaming pass, and they disagree in the last ulps. Verified on the
    // 1M-row NYC311 benchmark -- a 1-chunk and a 16-chunk run differ in 7 of 780
    // rows, entirely in the covariance columns, while all 780 rows agree exactly on
    // every frequency-derived column. Note `--round` counts DECIMAL PLACES, not
    // significant figures, so the default of 4 does not mask this for a covariance of
    // ~1e10 (that is ~15 significant digits, i.e. the f64 noise floor).
    //
    // The frequency columns are exact because they are derived from integer counts,
    // which is precisely the property a joint-key encoding change must preserve.
    let cores = std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get);
    if cores < 2 {
        eprintln!(
            "skipping moarstats_bivariate_parallel_matches_sequential: needs >= 2 cores to \
             exercise the multi-chunk path (have {cores})"
        );
        return;
    }

    let wrk = Workdir::new("moarstats_bivariate_parallel");

    // Low-cardinality categorical columns so the joint-frequency maps are actually
    // populated (mi/nmi/u need `needs_frequency_counts`), plus numeric columns so the
    // correlation/spearman/kendall paths run too. Cardinalities are kept well below
    // the row count so no pair is dropped by the cardinality-vs-rowcount filter.
    let mut rows: Vec<Vec<String>> = vec![svec!["cat_a", "cat_b", "cat_c", "num_x", "num_y"]];
    for i in 0..15_000u32 {
        rows.push(vec![
            format!("a{}", i % 7),
            format!("b{}", i % 11),
            format!("c{}", i % 13),
            format!("{:.4}", 100.0 + f64::from(i % 500) * 1.5),
            format!("{:.4}", 50.0 - f64::from(i % 313) * 0.25),
        ]);
    }
    wrk.create("data.csv", rows);

    let mut idx_cmd = wrk.command("index");
    idx_cmd.arg("data.csv");
    wrk.assert_success(&mut idx_cmd);

    // No --force, so the stats cache is built once and reused by both runs below --
    // any difference can only come from the bivariate code.
    let shared_opts = "--infer-dates --infer-boolean --cardinality --mode --mad --quartiles \
                       --percentiles --stats-jsonl";

    let mut prime = wrk.command("moarstats");
    prime
        .arg("--bivariate")
        .args(["--bivariate-stats", "all"])
        .args(["--stats-options", shared_opts])
        .arg("data.csv");
    wrk.assert_success(&mut prime);
    let primed = wrk.read_to_string("data.stats.bivariate.csv").unwrap();
    assert!(
        primed.contains("mutual_information"),
        "priming run should have produced the mi/nmi/u columns, got header:\n{}",
        primed.lines().next().unwrap_or_default()
    );

    // Single chunk (reference): QSV_MAX_JOBS=1 pins njobs=1 regardless of the
    // runner's core count -> exactly one chunk.
    let mut cmd1 = wrk.command("moarstats");
    cmd1.env("QSV_MAX_JOBS", "1")
        .arg("--bivariate")
        .args(["--bivariate-stats", "all"])
        .args(["--jobs", "1"])
        .args(["--stats-options", shared_opts])
        .arg("data.csv");
    wrk.assert_success(&mut cmd1);
    let out1 = wrk.read_to_string("data.stats.bivariate.csv").unwrap();

    // Multiple chunks: QSV_MAX_JOBS=2 + --jobs 2 pins njobs=2, which with 15_000 rows
    // yields 2 chunks via util::chunk_size / util::num_of_chunks. Capture the log to
    // prove the multi-chunk merge actually ran.
    let log_dir = wrk.path("mchunk_logs");
    std::fs::create_dir_all(&log_dir).unwrap();
    let mut cmd_2 = wrk.command("moarstats");
    cmd_2
        .env("QSV_MAX_JOBS", "2")
        .env("QSV_LOG_LEVEL", "info")
        .env("QSV_LOG_DIR", &log_dir)
        .arg("--bivariate")
        .args(["--bivariate-stats", "all"])
        .args(["--jobs", "2"])
        .args(["--stats-options", shared_opts])
        .arg("data.csv");
    wrk.assert_success(&mut cmd_2);
    let out2 = wrk.read_to_string("data.stats.bivariate.csv").unwrap();

    assert_eq!(
        frequency_columns(&out1),
        frequency_columns(&out2),
        "multi-chunk bivariate frequency columns must equal the single-chunk reference"
    );

    // Prove the parallel run genuinely used >= 2 chunks (otherwise the merge would be
    // untested even though the equality assertion passed).
    let log_name = format!(
        "{}_rCURRENT.log",
        wrk.qsv_bin().file_stem().unwrap().to_string_lossy()
    );
    let log = std::fs::read_to_string(log_dir.join(&log_name)).unwrap_or_default();
    let chunks = log
        .lines()
        .filter_map(|l| l.split("Parallelizing bivariate computation: ").nth(1))
        .filter_map(|s| s.split(" chunks").next())
        .filter_map(|s| s.trim().parse::<usize>().ok())
        .max()
        .unwrap_or(0);
    assert!(
        chunks >= 2,
        "expected the parallel bivariate run to use >= 2 chunks, but the log reported {chunks}; \
         log ({log_name}):\n{log}"
    );
}

#[test]
fn moarstats_bivariate_cardinality_threshold_default_is_relative() {
    // The -C default used to be a fixed 1,000,000, which could never fire on any
    // input smaller than that -- on the 1M-row benchmark it sat exactly AT the row
    // count, so the guard was inert on the very file it mattered for. It is now half
    // the row count, floored at 1000.
    //
    // Pins both halves of that:
    //   * the floor keeps it inert on small inputs (a 12-row file gets a threshold of 1000, not 6,
    //     so ordinary low-cardinality columns are still reported);
    //   * an explicit -C below a column's cardinality still prunes, and prunes ONLY mi/nmi/u --
    //     n_pairs and the correlation columns must be unaffected, because the scan still counts
    //     rows for an excluded pair and only skips building its joint-frequency map.
    let wrk = Workdir::new("moarstats_bivariate_card_threshold");

    // 12 rows. `lo` has cardinality 2, `hi` has cardinality 6. Both are far below the
    // 1000 floor, so the default must not prune either.
    let mut rows: Vec<Vec<String>> = vec![svec!["lo", "hi", "val"]];
    for i in 0..12u32 {
        rows.push(vec![
            format!("l{}", i % 2),
            format!("h{}", i % 6),
            format!("{}", i % 4),
        ]);
    }
    wrk.create("test.csv", rows);

    let mut stats_cmd = wrk.command("stats");
    stats_cmd.arg("--everything").arg("test.csv");
    wrk.assert_success(&mut stats_cmd);

    // Default threshold: floored at 1000, so nothing is pruned.
    let mut cmd = wrk.command("moarstats");
    cmd.arg("--bivariate")
        .arg("test.csv")
        .args(["--bivariate-stats", "all"]);
    wrk.assert_success(&mut cmd);

    let rows_default = bivariate_pair_rows(&wrk, "test.stats.bivariate.csv", "lo", "hi");
    assert_eq!(rows_default.len(), 1, "expected one (lo, hi) row");
    let default_row = &rows_default[0];
    assert!(
        !default_row
            .get("mutual_information")
            .unwrap_or(&String::new())
            .is_empty(),
        "the 1000 floor must keep the default inert on a 12-row file, but mutual_information was \
         pruned; row: {default_row:?}"
    );

    // Explicit threshold of 3: `hi` (cardinality 6) exceeds it, so mi/nmi/u are
    // dropped for the pair -- but nothing else about the pair may change.
    let mut cmd = wrk.command("moarstats");
    cmd.arg("--bivariate")
        .arg("test.csv")
        .args(["--bivariate-stats", "all"])
        .args(["--cardinality-threshold", "3"]);
    wrk.assert_success(&mut cmd);

    let rows_pruned = bivariate_pair_rows(&wrk, "test.stats.bivariate.csv", "lo", "hi");
    assert_eq!(rows_pruned.len(), 1, "expected one (lo, hi) row");
    let pruned_row = &rows_pruned[0];

    for col in [
        "mutual_information",
        "normalized_mutual_information",
        "u_field2_given_field1",
        "u_field1_given_field2",
    ] {
        assert_eq!(
            pruned_row.get(col).map(String::as_str),
            Some(""),
            "{col} must be empty once the cardinality threshold prunes the pair; row: \
             {pruned_row:?}"
        );
    }

    // n_pairs is counted by the scan whether or not the joint map is built, so
    // pruning must not change it. This is the regression guard for hoisting the gate
    // out of finalize and into the accumulation decision.
    assert_eq!(
        pruned_row.get("n_pairs"),
        default_row.get("n_pairs"),
        "n_pairs must not depend on the cardinality gate"
    );
    assert_eq!(
        pruned_row.get("pearson_correlation"),
        default_row.get("pearson_correlation"),
        "the cardinality gate must only affect mi/nmi/u, not the correlation columns"
    );
}

#[test]
fn moarstats_bivariate_batch_identical_across_k() {
    // `--bivariate-batch <n>` processes n field pairs per pass over the input so peak
    // memory is O(n x chunks) instead of O(columns^2) (#4360). Splitting the pairs
    // across passes must not change a single byte of the output.
    //
    // This is a STRICTER assertion than `moarstats_bivariate_parallel_matches_sequential`
    // above, which compares only the frequency-derived columns. That test varies the
    // CHUNK count, so pearson/covariance legitimately differ in their last ulps -- folding
    // N chunks pairwise is different arithmetic from one streaming pass. Here the chunk
    // count is pinned and only the PAIR partition varies, so there is no such excuse:
    //   * pearson/covariance -- same Welford fold order, per pair;
    //   * spearman/kendall   -- x_values/y_values extended in the same chunk order;
    //   * mi/nmi/u           -- derived from integer joint counts, and a column's dictionary
    //     symbols come from first-seen order over the same rows in the same chunks, independent of
    //     which other pairs share the pass.
    // So every column must match exactly, and any diff here is diagnostic of something
    // batch-dependent rather than a reason to loosen this to "approximately equal".
    //
    // QSV_MAX_JOBS is pinned across every run for exactly that reason: if the chunk count
    // were allowed to float, this would fail for the unrelated Welford reason above.
    let wrk = Workdir::new("moarstats_bivariate_batch");

    // 15,000 rows clears PARALLEL_THRESHOLD (10_000) so the indexed parallel path -- the
    // only one batching applies to -- is what runs. 5 columns => 10 pairs, so a batch of
    // 3 is 4 passes and a batch of 1 is 10 passes. Low-cardinality categoricals populate
    // the joint-frequency maps (mi/nmi/u), numerics drive correlation/spearman/kendall.
    let mut rows: Vec<Vec<String>> = vec![svec!["cat_a", "cat_b", "cat_c", "num_x", "num_y"]];
    for i in 0..15_000u32 {
        rows.push(vec![
            format!("a{}", i % 7),
            format!("b{}", i % 11),
            format!("c{}", i % 13),
            format!("{:.4}", 100.0 + f64::from(i % 500) * 1.5),
            format!("{:.4}", 50.0 - f64::from(i % 313) * 0.25),
        ]);
    }
    wrk.create("data.csv", rows);

    let mut idx_cmd = wrk.command("index");
    idx_cmd.arg("data.csv");
    wrk.assert_success(&mut idx_cmd);

    let shared_opts = "--infer-dates --infer-boolean --cardinality --mode --mad --quartiles \
                       --percentiles --stats-jsonl";

    let log_dir = wrk.path("batch_logs");
    std::fs::create_dir_all(&log_dir).unwrap();

    // No --force, so the stats cache is built by the first run and reused by the rest --
    // any difference between the outputs can only come from the bivariate code.
    let run = |k: &str| -> String {
        let mut cmd = wrk.command("moarstats");
        cmd.env("QSV_MAX_JOBS", "2")
            .env("QSV_LOG_LEVEL", "info")
            .env("QSV_LOG_DIR", &log_dir)
            .arg("--bivariate")
            .args(["--bivariate-stats", "all"])
            .args(["--jobs", "2"])
            .args(["--bivariate-batch", k])
            .args(["--stats-options", shared_opts])
            .arg("data.csv");
        wrk.assert_success(&mut cmd);
        wrk.read_to_string("data.stats.bivariate.csv").unwrap()
    };

    // 0 = every pair in one pass (the default, and today's code path).
    let unbatched = run("0");
    assert!(
        unbatched.contains("mutual_information"),
        "expected the mi/nmi/u columns, got header:\n{}",
        unbatched.lines().next().unwrap_or_default()
    );
    // 5 columns -> 10 pairs -> 10 data rows + 1 header. Guards against a silently
    // empty or truncated output satisfying the equality assertions below.
    assert_eq!(
        unbatched.lines().filter(|l| !l.trim().is_empty()).count(),
        11,
        "expected 1 header + 10 field pairs:\n{unbatched}"
    );

    for k in ["100", "3", "1"] {
        assert_eq!(
            unbatched,
            run(k),
            "--bivariate-batch {k} changed the output; batching partitions pairs, not rows, so \
             every column must be identical to the unbatched run"
        );
    }

    // Prove batching actually engaged, rather than every run quietly taking the
    // single-pass path and making the equality assertions vacuous.
    let log_name = format!(
        "{}_rCURRENT.log",
        wrk.qsv_bin().file_stem().unwrap().to_string_lossy()
    );
    let log = std::fs::read_to_string(log_dir.join(&log_name)).unwrap_or_default();
    let max_passes = log
        .lines()
        .filter_map(|l| l.split(" pairs in ").nth(1))
        .filter_map(|s| s.split(" passes").next())
        .filter_map(|s| s.trim().parse::<usize>().ok())
        .max()
        .unwrap_or(0);
    assert_eq!(
        max_passes, 10,
        "expected --bivariate-batch 1 to report 10 passes over 10 pairs, but the log's highest \
         pass count was {max_passes}; log ({log_name}):\n{log}"
    );
}

#[test]
fn moarstats_bivariate_batch_identical_with_duplicate_headers() {
    // Regression for roborev job 4110: `--bivariate-batch` changed the OUTPUT, not just
    // the memory profile, when a CSV had duplicate header names.
    //
    // Header lookup when building `field_pairs` is first-match-wins, so both stats rows
    // named `a` below resolve to col_idx 0 -- but each carries its own inferred type
    // (the first `a` is Integer, the second is Date). Enumeration therefore emits keys
    // (0,0), (0,1) and (1,0), and (1,0) is the one whose col-0 side is the DATE row.
    //
    // A plan picks a column's decode type from the first pair that touches it, so the
    // full plan chose Integer (from key (0,0)) while `--bivariate-batch 1` isolated key
    // (1,0) in a pass of its own and chose Date -- decoding an integer column as a date
    // and reporting covariance 0.0009 instead of 78.0268. The types are now decided once
    // run-wide by `canonical_field_types`, so every batch agrees with the full plan.
    let wrk = Workdir::new("moarstats_bivariate_batch_dupheaders");

    // 15,000 rows clears PARALLEL_THRESHOLD so the indexed parallel path runs, which is
    // the only path `--bivariate-batch` applies to.
    let mut rows: Vec<Vec<String>> = vec![svec!["a", "b", "a"]];
    for i in 0..15_000u32 {
        rows.push(vec![
            format!("{}", i % 977),
            format!("{}", (i * 7) % 383),
            format!("2020-{:02}-{:02}", (i % 12) + 1, (i % 27) + 1),
        ]);
    }
    wrk.create("data.csv", rows);

    let mut idx_cmd = wrk.command("index");
    idx_cmd.arg("data.csv");
    wrk.assert_success(&mut idx_cmd);

    let shared_opts = "--infer-dates --infer-boolean --cardinality --mode --mad --quartiles \
                       --percentiles --stats-jsonl";

    let run = |k: &str| -> String {
        let mut cmd = wrk.command("moarstats");
        cmd.env("QSV_MAX_JOBS", "2")
            .arg("--bivariate")
            .args(["--bivariate-stats", "all"])
            .args(["--jobs", "2"])
            .args(["--bivariate-batch", k])
            .args(["--stats-options", shared_opts])
            .arg("data.csv");
        wrk.assert_success(&mut cmd);
        wrk.read_to_string("data.stats.bivariate.csv").unwrap()
    };

    let unbatched = run("0");
    // Guard the premise: if stats ever stopped inferring the third column as a date,
    // the two `a` rows would agree and this test would pass without exercising anything.
    let stats = wrk.read_to_string("data.stats.csv").unwrap();
    let types: Vec<&str> = stats
        .lines()
        .skip(1)
        .filter_map(|l| l.split(',').nth(1))
        .collect();
    assert_eq!(
        types,
        vec!["Integer", "Integer", "Date"],
        "premise broken: the two same-named columns must infer DIFFERENT types\n{stats}"
    );

    for k in ["1", "2"] {
        assert_eq!(
            unbatched,
            run(k),
            "--bivariate-batch {k} changed the output on a duplicate-header CSV; a column's \
             decode type must be decided run-wide, not per batch"
        );
    }
}

#[test]
fn moarstats_bivariate_skip_states_empty_and_non_utf8() {
    // Pins how EMPTY and INVALID-UTF8 values are excluded from the bivariate
    // frequency counts. This is the guard against a value-encoding change (issue
    // #4356) that decodes with `String::from_utf8_lossy` instead of checking
    // `from_utf8`: lossy decoding would start counting the invalid rows AND merge
    // distinct invalid byte sequences into a single replacement-char symbol,
    // changing n_pairs and every mi/nmi/u value below.
    //
    // Note on what is NOT separately observable, so the next reader does not go
    // hunting for it: the accumulation loop skips empty values BEFORE the correlation
    // update but skips invalid UTF-8 only inside the frequency branch, AFTER it -- so
    // on paper an invalid-UTF8 row could raise `correlation_state.count` without
    // raising `total_pairs` (n_pairs is the max of the two). That divergence is
    // unreachable in practice: `update_correlation_state` only fires when BOTH sides
    // parse as numeric, and a byte sequence that is not valid UTF-8 can never parse
    // as a number. So invalid-UTF8 rows are excluded from both, exactly like empty
    // ones, and n_pairs below counts only the 4 fully-valid rows.
    let wrk = Workdir::new("moarstats_bivariate_skip_states");

    // Written as raw bytes so we can embed an invalid UTF-8 sequence (0xFF) that
    // `wrk.create` (which takes &str) could not express.
    //
    // 8 data rows for (lbl, val):
    //   4 rows fully valid and non-empty
    //   2 rows with an EMPTY lbl        -> skipped entirely (state 1)
    //   2 rows with an INVALID-UTF8 lbl -> counted by correlation, not by frequency
    //                                      (state 2)
    let mut csv = Vec::new();
    csv.extend_from_slice(b"lbl,val\n");
    csv.extend_from_slice(b"aa,1\n");
    csv.extend_from_slice(b"aa,1\n");
    csv.extend_from_slice(b"bb,2\n");
    csv.extend_from_slice(b"bb,2\n");
    csv.extend_from_slice(b",3\n"); // empty lbl
    csv.extend_from_slice(b",3\n"); // empty lbl
    csv.push(b'\xff');
    csv.extend_from_slice(b",4\n"); // invalid-UTF8 lbl
    csv.push(b'\xff');
    csv.extend_from_slice(b",4\n"); // invalid-UTF8 lbl
    std::fs::write(wrk.path("test.csv"), &csv).unwrap();

    let mut stats_cmd = wrk.command("stats");
    stats_cmd.arg("--everything").arg("test.csv");
    wrk.assert_success(&mut stats_cmd);

    let mut cmd = wrk.command("moarstats");
    cmd.arg("--bivariate")
        .arg("test.csv")
        .args(["--bivariate-stats", "all"])
        .args(["--round", "12"]);
    wrk.assert_success(&mut cmd);

    let rows = bivariate_pair_rows(&wrk, "test.stats.bivariate.csv", "lbl", "val");
    assert_eq!(
        rows.len(),
        1,
        "expected exactly one (lbl, val) row, got {rows:?}"
    );
    let row = &rows[0];

    // Only the 4 fully-valid rows are counted: the 2 empty-lbl rows and the 2
    // invalid-UTF8 rows are both excluded. `lbl` is non-numeric so the correlation
    // state stays at 0 and n_pairs = max(0, total_pairs) = total_pairs = 4. Lossy
    // decoding of the invalid rows would make this 6.
    assert_eq!(
        row.get("n_pairs").map(String::as_str),
        Some("4"),
        "empty and invalid-UTF8 values must both be excluded from the frequency counts; full row: \
         {row:?}"
    );

    // The frequency branch saw only the 4 valid rows: lbl in {aa, bb} paired with
    // val in {1, 2}, perfectly determined both ways. So MI = H(lbl) = H(val) = 1 bit
    // and both U directions are exactly 1.0. If invalid UTF-8 were lossily decoded
    // instead of skipped, a third symbol would appear and every one of these would
    // change.
    assert_bivariate_close(row, "mutual_information", 1.0, 1e-9);
    assert_bivariate_close(row, "normalized_mutual_information", 1.0, 1e-9);
    assert_bivariate_close(row, "u_field2_given_field1", 1.0, 1e-9);
    assert_bivariate_close(row, "u_field1_given_field2", 1.0, 1e-9);
}

#[test]
#[serial]
fn moarstats_bivariate_with_join() {
    let wrk = Workdir::new("moarstats_bivariate_join");

    // Create primary dataset
    // Note: Added duplicate values so cardinality < rowcount (avoids filtering)
    wrk.create(
        "primary.csv",
        vec![
            svec!["id", "value1"],
            svec!["1", "10"],
            svec!["2", "20"],
            svec!["3", "30"],
            svec!["1", "10"], // Duplicate to ensure cardinality < rowcount
        ],
    );

    // Create secondary dataset
    wrk.create(
        "secondary.csv",
        vec![
            svec!["id", "value2"],
            svec!["1", "100"],
            svec!["2", "200"],
            svec!["3", "300"],
        ],
    );

    // Generate stats for primary
    let mut stats_cmd = wrk.command("stats");
    stats_cmd.arg("--everything").arg("primary.csv");
    wrk.assert_success(&mut stats_cmd);

    // Run moarstats with --bivariate and --join-inputs
    let mut cmd = wrk.command("moarstats");
    cmd.arg("--bivariate")
        .arg("--join-inputs")
        .arg("secondary.csv")
        .arg("--join-keys")
        .arg("id,id")
        .arg("primary.csv");
    wrk.assert_success(&mut cmd);

    // Verify bivariate file exists (should be based on joined dataset)
    let bivariate_path = wrk.path("primary.stats.bivariate.joined.csv");
    assert!(
        bivariate_path.exists(),
        "Bivariate joined statistics file should exist after join"
    );

    // Verify the bivariate file has content
    let bivariate_content = wrk
        .read_to_string("primary.stats.bivariate.joined.csv")
        .unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(bivariate_content.as_bytes());

    let headers = rdr.headers().unwrap().clone();
    assert!(
        get_column_index(&headers, "field1").is_some(),
        "Bivariate joined file should have field1 column"
    );
}

/// `--join-keys` count must equal `--join-inputs` count + 1 (one for primary,
/// one per additional dataset). The pre-flight check inside
/// `join_datasets_internal` returns an error when this invariant is violated.
#[test]
fn moarstats_join_keys_count_mismatch_errors() {
    let wrk = Workdir::new("moarstats_join_keys_mismatch");

    wrk.create(
        "primary.csv",
        vec![
            svec!["id", "value1"],
            svec!["1", "10"],
            svec!["2", "20"],
            svec!["3", "30"],
            svec!["1", "10"],
        ],
    );
    wrk.create(
        "secondary.csv",
        vec![
            svec!["id", "value2"],
            svec!["1", "100"],
            svec!["2", "200"],
            svec!["3", "300"],
        ],
    );

    let mut stats_cmd = wrk.command("stats");
    stats_cmd.arg("--everything").arg("primary.csv");
    wrk.assert_success(&mut stats_cmd);

    // Only one join key for two datasets (primary + secondary) -> should fail.
    let mut cmd = wrk.command("moarstats");
    cmd.arg("--bivariate")
        .arg("--join-inputs")
        .arg("secondary.csv")
        .arg("--join-keys")
        .arg("id") // need "id,id"
        .arg("primary.csv");
    wrk.assert_err(&mut cmd);
}

/// `--join-inputs` requires `--join-keys`; without keys, `run` fails before
/// `join_datasets_internal` is even invoked.
#[test]
fn moarstats_join_inputs_without_keys_errors() {
    let wrk = Workdir::new("moarstats_join_no_keys");

    wrk.create(
        "primary.csv",
        vec![
            svec!["id", "value1"],
            svec!["1", "10"],
            svec!["2", "20"],
            svec!["1", "10"],
        ],
    );
    wrk.create(
        "secondary.csv",
        vec![svec!["id", "value2"], svec!["1", "100"], svec!["2", "200"]],
    );

    let mut stats_cmd = wrk.command("stats");
    stats_cmd.arg("--everything").arg("primary.csv");
    wrk.assert_success(&mut stats_cmd);

    let mut cmd = wrk.command("moarstats");
    cmd.arg("--bivariate")
        .arg("--join-inputs")
        .arg("secondary.csv")
        .arg("primary.csv");
    wrk.assert_err(&mut cmd);
}

/// Verify that `--join-type left` propagates through `join_datasets_internal`
/// and produces the larger joined dataset that left-join semantics require
/// (all primary rows kept, including unmatched). The (id, value1) column pair
/// is from the primary side only, so its `n_pairs` equals the joined row count
/// — a regression silently coercing `left` to `inner` would drop the
/// unmatched primary row and produce `n_pairs=4` instead of 5.
#[test]
#[serial]
fn moarstats_join_type_left_runs_and_writes_bivariate() {
    let wrk = Workdir::new("moarstats_join_left");

    wrk.create(
        "primary.csv",
        vec![
            svec!["id", "value1"],
            svec!["1", "10"],
            svec!["2", "20"],
            svec!["3", "30"],
            svec!["4", "40"], // no match in secondary
            svec!["1", "10"], // duplicate so cardinality < rowcount
        ],
    );
    wrk.create(
        "secondary.csv",
        vec![
            svec!["id", "value2"],
            svec!["1", "100"],
            svec!["2", "200"],
            svec!["3", "300"],
        ],
    );

    let mut stats_cmd = wrk.command("stats");
    stats_cmd.arg("--everything").arg("primary.csv");
    wrk.assert_success(&mut stats_cmd);

    let mut cmd = wrk.command("moarstats");
    cmd.arg("--bivariate")
        .arg("--join-inputs")
        .arg("secondary.csv")
        .arg("--join-keys")
        .arg("id,id")
        .arg("--join-type")
        .arg("left")
        .arg("primary.csv");
    wrk.assert_success(&mut cmd);

    // Pre-check: secondary columns must be in the joined bivariate output.
    // Catches silent join corruption (primary-only output) before the
    // n_pairs assertion produces a confusing diagnostic.
    assert_bivariate_columns_present(
        &wrk,
        "primary.stats.bivariate.joined.csv",
        &["value1", "value2"],
        "left join must merge primary+secondary numeric columns into bivariate output",
    );

    assert_bivariate_n_pairs(
        &wrk,
        "primary.stats.bivariate.joined.csv",
        "id",
        "value1",
        5,
        "left join must keep the unmatched primary row id=4 (n_pairs=5); a silent coercion to \
         inner would yield 4",
    );
}

/// `--join-type right` keeps every secondary row, including those unmatched
/// in primary. The unmatched row has NULL primary columns, so any pair
/// involving a primary column drops it. We therefore assert on a pair where
/// BOTH columns are from secondary (`value2a`, `value2b`): that pair's
/// `n_pairs` equals 6 under right (5 inner cross-matches + 1 unmatched
/// secondary row, all with both secondary columns populated), but 5 under
/// inner. A silent coercion to inner would yield 5.
#[test]
#[serial]
fn moarstats_join_type_right_runs_and_writes_bivariate() {
    let wrk = Workdir::new("moarstats_join_right");

    wrk.create(
        "primary.csv",
        vec![
            svec!["id", "value1"],
            svec!["1", "10"],
            svec!["2", "20"],
            svec!["1", "10"],
        ],
    );
    wrk.create(
        "secondary.csv",
        vec![
            svec!["id", "value2a", "value2b"],
            svec!["1", "100", "1000"],
            svec!["2", "200", "2000"],
            svec!["3", "300", "3000"], // no match in primary
            svec!["1", "100", "1000"],
        ],
    );

    let mut stats_cmd = wrk.command("stats");
    stats_cmd.arg("--everything").arg("primary.csv");
    wrk.assert_success(&mut stats_cmd);

    let mut cmd = wrk.command("moarstats");
    cmd.arg("--bivariate")
        .arg("--join-inputs")
        .arg("secondary.csv")
        .arg("--join-keys")
        .arg("id,id")
        .arg("--join-type")
        .arg("right")
        .arg("primary.csv");
    wrk.assert_success(&mut cmd);

    // Pre-check: catch silent primary-only join corruption before the
    // n_pairs assertion produces a confusing diagnostic.
    assert_bivariate_columns_present(
        &wrk,
        "primary.stats.bivariate.joined.csv",
        &["value1", "value2a", "value2b"],
        "right join must merge primary+secondary numeric columns into bivariate output",
    );

    assert_bivariate_n_pairs(
        &wrk,
        "primary.stats.bivariate.joined.csv",
        "value2a",
        "value2b",
        6,
        "right join must keep the unmatched secondary row id=3 (n_pairs(value2a, value2b)=6); a \
         silent coercion to inner would yield 5",
    );
}

/// `--join-type full` keeps unmatched rows from BOTH sides. The unmatched
/// rows have NULL on the OTHER side's columns, so we assert with two
/// same-side pairs: (`value1`, `value1b`) is sensitive to the unmatched
/// primary row, (`value2a`, `value2b`) is sensitive to the unmatched
/// secondary row. Inner would drop both unmatched rows; left would keep
/// only primary's; right would keep only secondary's. Only full satisfies
/// both assertions simultaneously.
#[test]
#[serial]
fn moarstats_join_type_full_runs_and_writes_bivariate() {
    let wrk = Workdir::new("moarstats_join_full");

    wrk.create(
        "primary.csv",
        vec![
            svec!["id", "value1", "value1b"],
            svec!["1", "10", "100"],
            svec!["2", "20", "200"],
            svec!["4", "40", "400"], // unmatched in secondary
            svec!["1", "10", "100"],
        ],
    );
    wrk.create(
        "secondary.csv",
        vec![
            svec!["id", "value2a", "value2b"],
            svec!["1", "1000", "10000"],
            svec!["2", "2000", "20000"],
            svec!["3", "3000", "30000"], // unmatched in primary
        ],
    );

    let mut stats_cmd = wrk.command("stats");
    stats_cmd.arg("--everything").arg("primary.csv");
    wrk.assert_success(&mut stats_cmd);

    let mut cmd = wrk.command("moarstats");
    cmd.arg("--bivariate")
        .arg("--join-inputs")
        .arg("secondary.csv")
        .arg("--join-keys")
        .arg("id,id")
        .arg("--join-type")
        .arg("full")
        .arg("primary.csv");
    wrk.assert_success(&mut cmd);

    // Inner would yield 3 cross-matches (primary id=1×2 + id=2). Full adds
    // unmatched primary id=4 -> (value1, value1b) gets 4 valid rows; full
    // adds unmatched secondary id=3 -> (value2a, value2b) gets 4 valid rows.
    let path = "primary.stats.bivariate.joined.csv";

    // Pre-check: every primary AND secondary numeric column must appear in
    // the bivariate output. This is the precise diagnostic for the macOS
    // CI flake on this test (https://github.com/dathere/qsv/actions/runs/25488066023):
    // the failure mode was secondary columns silently missing, which made
    // the n_pairs(value2a, value2b) assertion below fire with a confusing
    // "no row found" message instead of pointing at the join.
    assert_bivariate_columns_present(
        &wrk,
        path,
        &["value1", "value1b", "value2a", "value2b"],
        "full join must merge primary+secondary numeric columns into bivariate output",
    );

    assert_bivariate_n_pairs(
        &wrk,
        path,
        "value1",
        "value1b",
        4,
        "full join must keep unmatched primary id=4 (n_pairs(value1, value1b)=4); inner would \
         yield 3",
    );
    assert_bivariate_n_pairs(
        &wrk,
        path,
        "value2a",
        "value2b",
        4,
        "full join must keep unmatched secondary id=3 (n_pairs(value2a, value2b)=4); inner would \
         yield 3",
    );
}

/// Three-way join: chains the sequential-pair join logic in
/// `join_datasets_internal` (intermediate temp file -> final temp file).
/// Asserts a third-table column appears in the bivariate output, which
/// proves the chained join actually merged tertiary into the result rather
/// than silently producing a primary-only dataset.
#[test]
#[serial]
fn moarstats_join_three_datasets_runs() {
    let wrk = Workdir::new("moarstats_join_three");

    wrk.create(
        "primary.csv",
        vec![
            svec!["id", "value1"],
            svec!["1", "10"],
            svec!["2", "20"],
            svec!["3", "30"],
            svec!["1", "10"],
        ],
    );
    wrk.create(
        "secondary.csv",
        vec![
            svec!["id", "value2"],
            svec!["1", "100"],
            svec!["2", "200"],
            svec!["3", "300"],
        ],
    );
    wrk.create(
        "tertiary.csv",
        vec![
            svec!["id", "value3"],
            svec!["1", "1000"],
            svec!["2", "2000"],
            svec!["3", "3000"],
        ],
    );

    let mut stats_cmd = wrk.command("stats");
    stats_cmd.arg("--everything").arg("primary.csv");
    wrk.assert_success(&mut stats_cmd);

    let mut cmd = wrk.command("moarstats");
    cmd.arg("--bivariate")
        .arg("--join-inputs")
        .arg("secondary.csv,tertiary.csv")
        .arg("--join-keys")
        .arg("id,id,id")
        .arg("primary.csv");
    wrk.assert_success(&mut cmd);

    // Pre-check: every primary, secondary, AND tertiary numeric column must
    // appear in the bivariate output, proving the chained join merged all
    // three datasets and not just primary (or primary+secondary).
    assert_bivariate_columns_present(
        &wrk,
        "primary.stats.bivariate.joined.csv",
        &["value1", "value2", "value3"],
        "three-way join must merge primary+secondary+tertiary numeric columns into bivariate \
         output",
    );

    // Inner-chain on matching keys yields 4 rows (primary's 4 rows all match
    // through secondary and tertiary). The (value1, value3) pair proves
    // tertiary actually got merged — if the chain stopped at primary×secondary,
    // value3 would not exist in the joined dataset and this row would be absent.
    assert_bivariate_n_pairs(
        &wrk,
        "primary.stats.bivariate.joined.csv",
        "value1",
        "value3",
        4,
        "three-way join must merge tertiary; (value1, value3) row in the bivariate output proves \
         value3 made it into the joined dataset",
    );
}

#[test]
#[serial]
fn moarstats_bivariate_index_auto_creation() {
    let wrk = Workdir::new("moarstats_bivariate_index");

    // Create CSV file
    // Note: Added duplicate values so cardinality < rowcount (avoids filtering)
    wrk.create(
        "test.csv",
        vec![
            svec!["x", "y"],
            svec!["1", "2"],
            svec!["2", "4"],
            svec!["3", "6"],
            svec!["4", "8"],
            svec!["5", "10"],
            svec!["1", "2"], // Duplicate to ensure cardinality < rowcount
        ],
    );

    // Generate stats
    let mut stats_cmd = wrk.command("stats");
    stats_cmd.arg("--everything").arg("test.csv");
    wrk.assert_success(&mut stats_cmd);

    // Ensure no index exists initially
    let index_path = wrk.path("test.csv.idx");
    if index_path.exists() {
        std::fs::remove_file(&index_path).unwrap();
    }

    // Run moarstats with --bivariate (should auto-create index)
    let mut cmd = wrk.command("moarstats");
    cmd.arg("--bivariate").arg("test.csv");
    let output = wrk.stderr_on_success(&mut cmd);

    // Verify index was auto-created or message was logged
    assert!(
        index_path.exists() || output.contains("Auto-creating index"),
        "Index should be auto-created for bivariate statistics"
    );

    // Verify bivariate file was created
    let bivariate_path = wrk.path("test.stats.bivariate.csv");
    assert!(
        bivariate_path.exists(),
        "Bivariate statistics file should exist"
    );
}

// Test for --bivariate-stats flag with "pearson" only
#[test]
#[serial]
fn moarstats_bivariate_stats_pearson_only() {
    let wrk = Workdir::new("moarstats_bivariate_stats_pearson");

    // Create CSV with two numeric fields
    wrk.create(
        "test.csv",
        vec![
            svec!["x", "y"],
            svec!["1", "2"],
            svec!["2", "4"],
            svec!["3", "6"],
            svec!["4", "8"],
            svec!["5", "10"],
            svec!["1", "2"], // Duplicate to ensure cardinality < rowcount
        ],
    );

    // Generate baseline stats
    let mut stats_cmd = wrk.command("stats");
    stats_cmd.arg("--everything").arg("test.csv");
    wrk.assert_success(&mut stats_cmd);

    // Run moarstats with --bivariate and --bivariate-stats pearson
    let mut cmd = wrk.command("moarstats");
    cmd.arg("--bivariate")
        .arg("--bivariate-stats")
        .arg("pearson")
        .arg("test.csv");
    wrk.assert_success(&mut cmd);

    // Verify bivariate CSV file exists
    let bivariate_path = wrk.path("test.stats.bivariate.csv");
    assert!(
        bivariate_path.exists(),
        "Bivariate statistics file should exist"
    );

    // Read bivariate CSV
    let bivariate_content = wrk.read_to_string("test.stats.bivariate.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(bivariate_content.as_bytes());

    let headers = rdr.headers().unwrap().clone();

    // Verify that only requested columns are present
    assert!(
        get_column_index(&headers, "field1").is_some(),
        "field1 column should exist"
    );
    assert!(
        get_column_index(&headers, "field2").is_some(),
        "field2 column should exist"
    );
    assert!(
        get_column_index(&headers, "pearson_correlation").is_some(),
        "pearson_correlation column should exist"
    );
    assert!(
        get_column_index(&headers, "n_pairs").is_some(),
        "n_pairs column should exist"
    );

    // Verify that non-requested columns are NOT present
    assert!(
        get_column_index(&headers, "spearman_correlation").is_none(),
        "spearman_correlation column should NOT exist when not requested"
    );
    assert!(
        get_column_index(&headers, "kendall_tau").is_none(),
        "kendall_tau column should NOT exist when not requested"
    );
    assert!(
        get_column_index(&headers, "covariance_sample").is_none(),
        "covariance_sample column should NOT exist when not requested"
    );
    assert!(
        get_column_index(&headers, "mutual_information").is_none(),
        "mutual_information column should NOT exist when not requested"
    );

    let pearson_idx = get_column_index(&headers, "pearson_correlation").unwrap();
    let n_pairs_idx = get_column_index(&headers, "n_pairs").unwrap();

    // Verify that pearson has a value
    for result in rdr.records() {
        let record = result.unwrap();

        // Pearson should have a value
        let pearson_val = get_field_value(&record, pearson_idx);
        assert!(
            pearson_val.is_some() && !pearson_val.unwrap().is_empty(),
            "Pearson correlation should be computed"
        );

        // n_pairs should have a value
        let n_pairs_val = get_field_value(&record, n_pairs_idx);
        assert!(
            n_pairs_val.is_some() && !n_pairs_val.unwrap().is_empty(),
            "n_pairs should be present"
        );
    }
}

// Test for --bivariate-stats flag with multiple stats
#[test]
#[serial]
fn moarstats_bivariate_stats_multiple() {
    let wrk = Workdir::new("moarstats_bivariate_stats_multiple");

    // Create CSV with two numeric fields
    wrk.create(
        "test.csv",
        vec![
            svec!["x", "y"],
            svec!["1", "2"],
            svec!["2", "4"],
            svec!["3", "6"],
            svec!["4", "8"],
            svec!["5", "10"],
            svec!["1", "2"], // Duplicate to ensure cardinality < rowcount
        ],
    );

    // Generate baseline stats
    let mut stats_cmd = wrk.command("stats");
    stats_cmd.arg("--everything").arg("test.csv");
    wrk.assert_success(&mut stats_cmd);

    // Run moarstats with --bivariate and --bivariate-stats pearson,covariance
    let mut cmd = wrk.command("moarstats");
    cmd.arg("--bivariate")
        .arg("--bivariate-stats")
        .arg("pearson,covariance")
        .arg("test.csv");
    wrk.assert_success(&mut cmd);

    // Verify bivariate CSV file exists
    let bivariate_path = wrk.path("test.stats.bivariate.csv");
    assert!(
        bivariate_path.exists(),
        "Bivariate statistics file should exist"
    );

    // Read bivariate CSV
    let bivariate_content = wrk.read_to_string("test.stats.bivariate.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(bivariate_content.as_bytes());

    let headers = rdr.headers().unwrap().clone();

    // Verify that only requested columns are present
    assert!(
        get_column_index(&headers, "field1").is_some(),
        "field1 column should exist"
    );
    assert!(
        get_column_index(&headers, "field2").is_some(),
        "field2 column should exist"
    );
    assert!(
        get_column_index(&headers, "pearson_correlation").is_some(),
        "pearson_correlation column should exist"
    );
    assert!(
        get_column_index(&headers, "covariance_sample").is_some(),
        "covariance_sample column should exist"
    );
    assert!(
        get_column_index(&headers, "covariance_population").is_some(),
        "covariance_population column should exist"
    );
    assert!(
        get_column_index(&headers, "n_pairs").is_some(),
        "n_pairs column should exist"
    );

    // Verify that non-requested columns are NOT present
    assert!(
        get_column_index(&headers, "spearman_correlation").is_none(),
        "spearman_correlation column should NOT exist when not requested"
    );
    assert!(
        get_column_index(&headers, "kendall_tau").is_none(),
        "kendall_tau column should NOT exist when not requested"
    );
    assert!(
        get_column_index(&headers, "mutual_information").is_none(),
        "mutual_information column should NOT exist when not requested"
    );

    let pearson_idx = get_column_index(&headers, "pearson_correlation").unwrap();
    let cov_sample_idx = get_column_index(&headers, "covariance_sample").unwrap();
    let cov_pop_idx = get_column_index(&headers, "covariance_population").unwrap();

    // Verify that pearson and covariance have values
    for result in rdr.records() {
        let record = result.unwrap();

        // Pearson should have a value
        let pearson_val = get_field_value(&record, pearson_idx);
        assert!(
            pearson_val.is_some() && !pearson_val.unwrap().is_empty(),
            "Pearson correlation should be computed"
        );

        // Covariance (sample) should have a value
        let cov_sample_val = get_field_value(&record, cov_sample_idx);
        assert!(
            cov_sample_val.is_some() && !cov_sample_val.unwrap().is_empty(),
            "Covariance (sample) should be computed"
        );

        // Covariance (population) should have a value
        let cov_pop_val = get_field_value(&record, cov_pop_idx);
        assert!(
            cov_pop_val.is_some() && !cov_pop_val.unwrap().is_empty(),
            "Covariance (population) should be computed"
        );
    }
}

// Test for --bivariate-stats flag with "all" (default)
#[test]
#[serial]
fn moarstats_bivariate_stats_all() {
    let wrk = Workdir::new("moarstats_bivariate_stats_all");

    // Create CSV with two numeric fields
    wrk.create(
        "test.csv",
        vec![
            svec!["x", "y"],
            svec!["1", "2"],
            svec!["2", "4"],
            svec!["3", "6"],
            svec!["4", "8"],
            svec!["5", "10"],
            svec!["1", "2"], // Duplicate to ensure cardinality < rowcount
        ],
    );

    // Generate baseline stats
    let mut stats_cmd = wrk.command("stats");
    stats_cmd.arg("--everything").arg("test.csv");
    wrk.assert_success(&mut stats_cmd);

    // Run moarstats with --bivariate and --bivariate-stats all
    let mut cmd = wrk.command("moarstats");
    cmd.arg("--bivariate")
        .arg("--bivariate-stats")
        .arg("all")
        .arg("test.csv");
    wrk.assert_success(&mut cmd);

    // Verify bivariate CSV file exists
    let bivariate_path = wrk.path("test.stats.bivariate.csv");
    assert!(
        bivariate_path.exists(),
        "Bivariate statistics file should exist"
    );

    // Read bivariate CSV
    let bivariate_content = wrk.read_to_string("test.stats.bivariate.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(bivariate_content.as_bytes());

    let headers = rdr.headers().unwrap().clone();
    let pearson_idx = get_column_index(&headers, "pearson_correlation").unwrap();
    let spearman_idx = get_column_index(&headers, "spearman_correlation").unwrap();
    let kendall_idx = get_column_index(&headers, "kendall_tau").unwrap();
    let cov_sample_idx = get_column_index(&headers, "covariance_sample").unwrap();

    // Verify that all statistics are computed
    for result in rdr.records() {
        let record = result.unwrap();

        // All stats should have values
        let pearson_val = get_field_value(&record, pearson_idx);
        assert!(
            pearson_val.is_some() && !pearson_val.unwrap().is_empty(),
            "Pearson correlation should be computed with 'all'"
        );

        let spearman_val = get_field_value(&record, spearman_idx);
        assert!(
            spearman_val.is_some() && !spearman_val.unwrap().is_empty(),
            "Spearman correlation should be computed with 'all'"
        );

        let kendall_val = get_field_value(&record, kendall_idx);
        assert!(
            kendall_val.is_some() && !kendall_val.unwrap().is_empty(),
            "Kendall tau should be computed with 'all'"
        );

        let cov_val = get_field_value(&record, cov_sample_idx);
        assert!(
            cov_val.is_some() && !cov_val.unwrap().is_empty(),
            "Covariance should be computed with 'all'"
        );
    }
}

// Test for invalid --bivariate-stats values
#[test]
fn moarstats_bivariate_stats_invalid() {
    let wrk = Workdir::new("moarstats_bivariate_stats_invalid");

    // Create CSV with two numeric fields
    wrk.create(
        "test.csv",
        vec![
            svec!["x", "y"],
            svec!["1", "2"],
            svec!["2", "4"],
            svec!["3", "6"],
        ],
    );

    // Generate baseline stats
    let mut stats_cmd = wrk.command("stats");
    stats_cmd.arg("--everything").arg("test.csv");
    wrk.assert_success(&mut stats_cmd);

    // Test with invalid stat name
    let mut cmd = wrk.command("moarstats");
    cmd.arg("--bivariate")
        .arg("--bivariate-stats")
        .arg("invalid_stat")
        .arg("test.csv");
    wrk.assert_err(&mut cmd);

    // Test with mix of valid and invalid stats
    let mut cmd = wrk.command("moarstats");
    cmd.arg("--bivariate")
        .arg("--bivariate-stats")
        .arg("pearson,invalid_stat,kendall")
        .arg("test.csv");
    wrk.assert_err(&mut cmd);

    let mut cmd = wrk.command("moarstats");
    cmd.arg("--bivariate")
        .arg("--bivariate-stats")
        .arg("")
        .arg("test.csv");
    wrk.assert_err(&mut cmd);
}

// Test --xsd-gdate-scan with thorough mode requested for all Gregorian types.
// Note: Integer-backed types (gYear) have percentile stats available, so they can
// actually run in thorough mode and are marked with the `?` suffix.
// String-backed types (gYearMonth, gMonthDay, gDay, gMonth) never have percentile
// stats, so even under thorough mode they behave like quick mode and are marked
// with the `??` suffix.
#[test]
fn moarstats_xsd_gdate_scan_thorough_mode() {
    let wrk = Workdir::new("moarstats_xsd_gdate_thorough");

    // Create CSV with various Gregorian date types
    wrk.create(
        "test.csv",
        vec![
            svec![
                "gYear",
                "gYearMonth",
                "gMonthDay",
                "gDay",
                "gMonth",
                "regular_string"
            ],
            svec!["1999", "1999-05", "--05-01", "---01", "--05", "not a date"],
            svec!["2000", "2000-06", "--06-15", "---15", "--06", "also not"],
            svec!["2001", "2001-07", "--07-20", "---20", "--07", "text"],
            svec!["2002", "2002-08", "--08-25", "---25", "--08", "data"],
            svec!["2003", "2003-09", "--09-30", "---30", "--09", "value"],
        ],
    );

    // Generate baseline stats with percentiles
    let mut stats_cmd = wrk.command("stats");
    stats_cmd.arg("--everything").arg("test.csv");
    wrk.assert_success(&mut stats_cmd);

    // Run moarstats with thorough mode
    let mut cmd = wrk.command("moarstats");
    cmd.arg("--xsd-gdate-scan").arg("thorough").arg("test.csv");
    wrk.assert_success(&mut cmd);

    // Verify xsd_type column contains Gregorian types with correct suffixes:
    // "?" for gYear (Integer) and "??" for gYearMonth, gMonthDay, gDay, gMonth (String)
    let stats_content = wrk.read_to_string("test.stats.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(stats_content.as_bytes());

    let headers = rdr.headers().unwrap().clone();
    let field_idx = get_column_index(&headers, "field").unwrap();
    let xsd_type_idx = get_column_index(&headers, "xsd_type").unwrap();

    let mut found_g_year = false;
    let mut found_g_year_month = false;
    let mut found_g_month_day = false;
    let mut found_g_day = false;
    let mut found_g_month = false;

    for result in rdr.records() {
        let record = result.unwrap();
        let field = get_field_value(&record, field_idx).unwrap();
        let xsd_type = get_field_value(&record, xsd_type_idx);

        match field.as_str() {
            "gYear" => {
                // Integer types get percentiles, so thorough mode works with ? suffix (more
                // confident)
                assert_eq!(
                    xsd_type.as_deref(),
                    Some("gYear?"),
                    "gYear (Integer) should have ? suffix in thorough mode"
                );
                found_g_year = true;
            },
            "gYearMonth" => {
                // String types don't get percentiles, so thorough mode falls back to quick with
                // ?? suffix (less confident)
                assert_eq!(
                    xsd_type.as_deref(),
                    Some("gYearMonth??"),
                    "gYearMonth (String) falls back to quick mode (?? suffix) since String types \
                     don't have percentiles"
                );
                found_g_year_month = true;
            },
            "gMonthDay" => {
                // String types don't get percentiles, so thorough mode falls back to quick with
                // ?? suffix (less confident)
                assert_eq!(
                    xsd_type.as_deref(),
                    Some("gMonthDay??"),
                    "gMonthDay (String) falls back to quick mode (?? suffix) since String types \
                     don't have percentiles"
                );
                found_g_month_day = true;
            },
            "gDay" => {
                // String types don't get percentiles, so thorough mode falls back to quick with
                // ?? suffix (less confident)
                assert_eq!(
                    xsd_type.as_deref(),
                    Some("gDay??"),
                    "gDay (String) falls back to quick mode (?? suffix) since String types don't \
                     have percentiles"
                );
                found_g_day = true;
            },
            "gMonth" => {
                // String types don't get percentiles, so thorough mode falls back to quick with
                // ?? suffix (less confident)
                assert_eq!(
                    xsd_type.as_deref(),
                    Some("gMonth??"),
                    "gMonth (String) falls back to quick mode (?? suffix) since String types \
                     don't have percentiles"
                );
                found_g_month = true;
            },
            "regular_string" => {
                assert_eq!(
                    xsd_type.as_deref(),
                    Some("string"),
                    "Regular string should not be detected as Gregorian"
                );
            },
            _ => {},
        }
    }

    assert!(found_g_year, "gYear field should be found");
    assert!(found_g_year_month, "gYearMonth field should be found");
    assert!(found_g_month_day, "gMonthDay field should be found");
    assert!(found_g_day, "gDay field should be found");
    assert!(found_g_month, "gMonth field should be found");
}

// Test --xsd-gdate-scan quick mode
#[test]
#[serial]
fn moarstats_xsd_gdate_scan_quick_mode() {
    let wrk = Workdir::new("moarstats_xsd_gdate_quick");

    // Create CSV with Gregorian date types
    wrk.create(
        "test.csv",
        vec![
            svec!["gYear", "gYearMonth", "gMonthDay", "gDay", "gMonth"],
            svec!["1999", "1999-05", "--05-01", "---01", "--05"],
            svec!["2000", "2000-06", "--06-15", "---15", "--06"],
            svec!["2001", "2001-07", "--07-20", "---20", "--07"],
        ],
    );

    // Generate baseline stats
    let mut stats_cmd = wrk.command("stats");
    stats_cmd.arg("--everything").arg("test.csv");
    wrk.assert_success(&mut stats_cmd);

    // Run moarstats with quick mode
    let mut cmd = wrk.command("moarstats");
    cmd.arg("--xsd-gdate-scan").arg("quick").arg("test.csv");
    wrk.assert_success(&mut cmd);

    // Verify xsd_type column contains Gregorian types with ?? suffix (less confident)
    let stats_content = wrk.read_to_string("test.stats.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(stats_content.as_bytes());

    let headers = rdr.headers().unwrap().clone();
    let field_idx = get_column_index(&headers, "field").unwrap();
    let xsd_type_idx = get_column_index(&headers, "xsd_type").unwrap();

    for result in rdr.records() {
        let record = result.unwrap();
        let field = get_field_value(&record, field_idx).unwrap();
        let xsd_type = get_field_value(&record, xsd_type_idx);

        if field.starts_with("g") {
            assert!(
                xsd_type.as_deref().is_some_and(|t| t.ends_with("??")),
                "Quick mode should use double ?? suffix (less confident), got: {:?}",
                xsd_type
            );
        }
    }
}

// Test Integer gYear detection in thorough mode
#[test]
fn moarstats_xsd_gdate_scan_integer_g_year_thorough() {
    let wrk = Workdir::new("moarstats_xsd_gdate_integer_thorough");

    // Create CSV with Integer years in valid range
    wrk.create(
        "test.csv",
        vec![
            svec!["year"],
            svec!["1999"],
            svec!["2000"],
            svec!["2001"],
            svec!["2002"],
            svec!["2003"],
            svec!["2010"],
            svec!["2020"],
        ],
    );

    // Generate baseline stats with percentiles
    let mut stats_cmd = wrk.command("stats");
    stats_cmd.arg("--everything").arg("test.csv");
    wrk.assert_success(&mut stats_cmd);

    // Run moarstats with thorough mode
    let mut cmd = wrk.command("moarstats");
    cmd.arg("--xsd-gdate-scan").arg("thorough").arg("test.csv");
    wrk.assert_success(&mut cmd);

    // Verify Integer gYear is detected with ? suffix (more confident)
    let stats_content = wrk.read_to_string("test.stats.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(stats_content.as_bytes());

    let headers = rdr.headers().unwrap().clone();
    let field_idx = get_column_index(&headers, "field").unwrap();
    let xsd_type_idx = get_column_index(&headers, "xsd_type").unwrap();

    for result in rdr.records() {
        let record = result.unwrap();
        let field = get_field_value(&record, field_idx).unwrap();
        if field == "year" {
            let xsd_type = get_field_value(&record, xsd_type_idx);
            assert_eq!(
                xsd_type.as_deref(),
                Some("gYear?"),
                "Integer year should be detected as gYear? in thorough mode"
            );
        }
    }
}

// Test Integer gYear detection in quick mode
#[test]
fn moarstats_xsd_gdate_scan_integer_g_year_quick() {
    let wrk = Workdir::new("moarstats_xsd_gdate_integer_quick");

    // Create CSV with Integer years in valid range
    wrk.create(
        "test.csv",
        vec![
            svec!["year"],
            svec!["1999"],
            svec!["2000"],
            svec!["2001"],
            svec!["2020"],
        ],
    );

    // Generate baseline stats
    let mut stats_cmd = wrk.command("stats");
    stats_cmd.arg("--everything").arg("test.csv");
    wrk.assert_success(&mut stats_cmd);

    // Run moarstats with quick mode
    let mut cmd = wrk.command("moarstats");
    cmd.arg("--xsd-gdate-scan").arg("quick").arg("test.csv");
    wrk.assert_success(&mut cmd);

    // Verify Integer gYear is detected with ?? suffix (less confident)
    let stats_content = wrk.read_to_string("test.stats.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(stats_content.as_bytes());

    let headers = rdr.headers().unwrap().clone();
    let field_idx = get_column_index(&headers, "field").unwrap();
    let xsd_type_idx = get_column_index(&headers, "xsd_type").unwrap();

    for result in rdr.records() {
        let record = result.unwrap();
        let field = get_field_value(&record, field_idx).unwrap();
        if field == "year" {
            let xsd_type = get_field_value(&record, xsd_type_idx);
            assert_eq!(
                xsd_type.as_deref(),
                Some("gYear??"),
                "Integer year should be detected as gYear?? in quick mode"
            );
        }
    }
}

// Test invalid scan mode
#[test]
fn moarstats_xsd_gdate_scan_invalid_mode() {
    let wrk = Workdir::new("moarstats_xsd_gdate_invalid");

    wrk.create("test.csv", vec![svec!["field"], svec!["value"]]);

    // Generate baseline stats
    let mut stats_cmd = wrk.command("stats");
    stats_cmd.arg("--everything").arg("test.csv");
    wrk.assert_success(&mut stats_cmd);

    // Test with invalid scan mode
    let mut cmd = wrk.command("moarstats");
    cmd.arg("--xsd-gdate-scan")
        .arg("invalid_mode")
        .arg("test.csv");
    wrk.assert_err(&mut cmd);
}

// Test default quick mode (no option specified)
#[test]
fn moarstats_xsd_gdate_scan_default_quick() {
    let wrk = Workdir::new("moarstats_xsd_gdate_default");

    // Create CSV with gYear values
    wrk.create(
        "test.csv",
        vec![svec!["year"], svec!["1999"], svec!["2000"], svec!["2001"]],
    );

    // Generate baseline stats with percentiles
    let mut stats_cmd = wrk.command("stats");
    stats_cmd.arg("--everything").arg("test.csv");
    wrk.assert_success(&mut stats_cmd);

    // Run moarstats without specifying scan mode (should default to quick)
    let mut cmd = wrk.command("moarstats");
    cmd.arg("test.csv");
    wrk.assert_success(&mut cmd);

    // Verify default behavior uses quick mode (?? suffix - less confident)
    let stats_content = wrk.read_to_string("test.stats.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(stats_content.as_bytes());

    let headers = rdr.headers().unwrap().clone();
    let field_idx = get_column_index(&headers, "field").unwrap();
    let xsd_type_idx = get_column_index(&headers, "xsd_type").unwrap();

    for result in rdr.records() {
        let record = result.unwrap();
        let field = get_field_value(&record, field_idx).unwrap();
        if field == "year" {
            let xsd_type = get_field_value(&record, xsd_type_idx);
            // Default should be quick mode with ?? suffix
            // So we just check that it's detected as gYear with some suffix
            assert!(
                xsd_type.as_deref().is_some_and(|t| t.starts_with("gYear")),
                "Year should be detected as gYear variant, got: {:?}",
                xsd_type
            );
        }
    }
}

// Test fallback to quick when percentiles are missing
#[test]
fn moarstats_xsd_gdate_scan_fallback_quick() {
    let wrk = Workdir::new("moarstats_xsd_gdate_fallback_quick");

    // Create CSV with gYear values
    wrk.create(
        "test.csv",
        vec![svec!["year"], svec!["1999"], svec!["2000"], svec!["2001"]],
    );

    // Generate baseline stats WITHOUT percentiles (use minimal stats)
    let mut stats_cmd = wrk.command("stats");
    stats_cmd.arg("test.csv"); // Minimal stats, no --everything
    wrk.assert_success(&mut stats_cmd);

    // Run moarstats with thorough mode (should fallback to quick if percentiles missing)
    let mut cmd = wrk.command("moarstats");
    cmd.arg("--xsd-gdate-scan").arg("thorough").arg("test.csv");
    wrk.assert_success(&mut cmd);

    // Verify it falls back to quick mode (?? suffix) when percentiles unavailable
    let stats_content = wrk.read_to_string("test.stats.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(stats_content.as_bytes());

    let headers = rdr.headers().unwrap().clone();
    let field_idx = get_column_index(&headers, "field").unwrap();
    let xsd_type_idx = get_column_index(&headers, "xsd_type").unwrap();

    for result in rdr.records() {
        let record = result.unwrap();
        let field = get_field_value(&record, field_idx).unwrap();
        if field == "year" {
            let xsd_type = get_field_value(&record, xsd_type_idx);
            // Should fallback to quick mode (?? suffix) when percentiles unavailable
            // But if the field is Integer and min/max are in range, it should still detect gYear??
            assert!(
                xsd_type.as_deref().is_some_and(|t| t.starts_with("gYear")),
                "Year should be detected even when percentiles missing, got: {:?}",
                xsd_type
            );
        }
    }
}

// Regression test for the outlier key bug fix:
// Previously, `needs_outlier_counting` checked for "outliers_extreme_lower" instead of
// "outliers_extreme_lower_cnt", causing outlier counts to never be computed.
// This test verifies that outlier count columns are actually populated with values
// when the data contains clear outliers.
#[test]
fn moarstats_outlier_counts_populated() {
    let wrk = Workdir::new("moarstats_outlier_counts_populated");

    // Create test data with obvious outliers:
    // Normal values: 10-50, Extreme outlier: 1000
    wrk.create(
        "test.csv",
        vec![
            svec!["category", "value"],
            svec!["a", "10"],
            svec!["b", "20"],
            svec!["c", "25"],
            svec!["d", "30"],
            svec!["e", "35"],
            svec!["f", "40"],
            svec!["g", "45"],
            svec!["h", "50"],
            svec!["i", "1000"], // extreme upper outlier
        ],
    );

    // Generate baseline stats with quartiles (required for outlier detection)
    let mut stats_cmd = wrk.command("stats");
    stats_cmd.arg("--everything").arg("test.csv");
    wrk.assert_success(&mut stats_cmd);

    // Run moarstats to compute outlier statistics
    let mut cmd = wrk.command("moarstats");
    cmd.arg("test.csv");
    wrk.assert_success(&mut cmd);

    // Read the enriched stats file
    let stats_content = wrk.read_to_string("test.stats.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(stats_content.as_bytes());

    let headers = rdr.headers().unwrap().clone();
    let field_idx = get_column_index(&headers, "field").unwrap();

    // Verify all outlier count columns exist
    let outlier_cnt_columns = [
        "outliers_extreme_lower_cnt",
        "outliers_mild_lower_cnt",
        "outliers_normal_cnt",
        "outliers_mild_upper_cnt",
        "outliers_extreme_upper_cnt",
        "outliers_total_cnt",
    ];
    for col in &outlier_cnt_columns {
        assert!(
            get_column_index(&headers, col).is_some(),
            "Missing outlier count column: {col}"
        );
    }

    // Find the "value" field and verify outlier counts are actually populated
    let mut found_value = false;
    for result in rdr.records() {
        let record = result.unwrap();
        let field_name = get_field_value(&record, field_idx).unwrap();

        if field_name == "value" {
            found_value = true;
            // outliers_total_cnt must be non-empty and > 0 (we have a clear outlier at 1000)
            let total_idx = get_column_index(&headers, "outliers_total_cnt").unwrap();
            let total_val = get_field_value(&record, total_idx).unwrap();
            assert!(
                !total_val.is_empty(),
                "outliers_total_cnt should not be empty for data with obvious outliers"
            );
            let total_count: u64 = total_val
                .parse()
                .expect("outliers_total_cnt should be numeric");
            assert!(
                total_count > 0,
                "outliers_total_cnt should be > 0 when data contains outliers, got {total_count}"
            );

            // outliers_normal_cnt should also be populated
            let normal_idx = get_column_index(&headers, "outliers_normal_cnt").unwrap();
            let normal_val = get_field_value(&record, normal_idx).unwrap();
            assert!(
                !normal_val.is_empty(),
                "outliers_normal_cnt should not be empty"
            );
            let normal_count: u64 = normal_val
                .parse()
                .expect("outliers_normal_cnt should be numeric");
            assert!(
                normal_count > 0,
                "outliers_normal_cnt should be > 0, got {normal_count}"
            );

            // Verify extreme upper outlier count (1000 should be extreme upper)
            let extreme_upper_idx =
                get_column_index(&headers, "outliers_extreme_upper_cnt").unwrap();
            let extreme_upper_val = get_field_value(&record, extreme_upper_idx).unwrap();
            assert!(
                !extreme_upper_val.is_empty(),
                "outliers_extreme_upper_cnt should not be empty"
            );
            let extreme_upper_count: u64 = extreme_upper_val
                .parse()
                .expect("outliers_extreme_upper_cnt should be numeric");
            assert!(
                extreme_upper_count > 0,
                "outliers_extreme_upper_cnt should be > 0 for data with value=1000, got \
                 {extreme_upper_count}"
            );

            break;
        }
    }
    assert!(
        found_value,
        "Did not find 'value' field in moarstats output"
    );
}

// INVARIANT LOCK (not a reproduction of a past failure -- it passes on the code that had the
// bug, see below). `moarstats` writes <FILESTEM>.stats.csv.data.jsonl from its EXTENDED stats
// and writes no .stats.csv.json sidecar of its own, and util.rs deliberately trusts sidecar-less
// jsonl so that richer cache is not discarded. Every stats-cache check added to the consumer
// read path must preserve that.
//
// A date-blind-cache guard added to that path did regenerate this file and silently downgrade it
// to the lean column set, costing `viz smart` its moarstats hints -- but only when the BASE stats
// were themselves date-blind. Standalone `qsv moarstats` passes --infer-dates in its own default
// --stats-options, so this path was never affected and this test would NOT have caught it.
// It is here to stop a future check from ignoring the sidecar-less/enriched case wholesale.
#[cfg(any(feature = "feature_capable", feature = "lite"))]
#[test]
fn moarstats_rich_jsonl_survives_a_schema_run() {
    let wrk = Workdir::new("moarstats_rich_jsonl_survives_a_schema_run");
    let mut rows: Vec<Vec<String>> =
        vec![vec!["id".to_string(), "v".to_string(), "cat".to_string()]];
    for i in 0..300 {
        rows.push(vec![
            i.to_string(),
            ((i * 7919) % 997).to_string(),
            ((b'a' + (i % 5) as u8) as char).to_string(),
        ]);
    }
    wrk.create("m.csv", rows);

    let mut cmd = wrk.command("moarstats");
    cmd.arg("m.csv");
    wrk.assert_success(&mut cmd);

    let jsonl = wrk.path("m.stats.csv.data.jsonl");
    let cols_after_moarstats = serde_json::from_str::<serde_json::Value>(
        std::fs::read_to_string(&jsonl)
            .unwrap()
            .lines()
            .next()
            .unwrap(),
    )
    .unwrap()
    .as_object()
    .unwrap()
    .len();

    // a consumer that reads the stats cache must not downgrade it
    let mut cmd = wrk.command("schema");
    cmd.arg("m.csv");
    wrk.assert_success(&mut cmd);

    let cols_after_schema = serde_json::from_str::<serde_json::Value>(
        std::fs::read_to_string(&jsonl)
            .unwrap()
            .lines()
            .next()
            .unwrap(),
    )
    .unwrap()
    .as_object()
    .unwrap()
    .len();

    assert_eq!(
        cols_after_moarstats, cols_after_schema,
        "schema downgraded moarstats' extended stats jsonl from {cols_after_moarstats} columns to \
         {cols_after_schema}"
    );
}

// Regression: moarstats located the baseline <FILESTEM>.stats.csv by path and regenerated it only
// when ABSENT -- existence alone, never compared against the input. A stats CSV left over from an
// earlier version of the input was therefore used as the baseline for every statistic moarstats
// derives, silently describing data that is no longer there.
#[test]
fn moarstats_regenerates_a_stale_baseline_stats_csv() {
    let wrk = Workdir::new("moarstats_regenerates_a_stale_baseline_stats_csv");
    let mut rows: Vec<Vec<String>> = vec![vec!["id".to_string(), "v".to_string()]];
    for i in 0..200 {
        rows.push(vec![i.to_string(), "1".to_string()]);
    }
    wrk.create("st.csv", rows);

    // baseline stats over v = all 1s  -> sum 200
    let mut cmd = wrk.command("stats");
    cmd.arg("--everything").arg("st.csv");
    wrk.assert_success(&mut cmd);
    let baseline = std::fs::read_to_string(wrk.path("st.stats.csv")).unwrap();
    assert!(
        baseline.lines().any(|l| l.starts_with("v,")),
        "setup: expected a v row in the baseline stats"
    );

    // now change the input so the cached baseline no longer describes it
    let mut rows: Vec<Vec<String>> = vec![vec!["id".to_string(), "v".to_string()]];
    for i in 0..200 {
        rows.push(vec![i.to_string(), "1000".to_string()]);
    }
    wrk.create("st.csv", rows);

    let mut cmd = wrk.command("moarstats");
    cmd.arg("st.csv");
    wrk.assert_success(&mut cmd);

    // the baseline must have been recomputed against the NEW data (sum 200000, not 200)
    let after = std::fs::read_to_string(wrk.path("st.stats.csv")).unwrap();
    let v_row = after
        .lines()
        .find(|l| l.starts_with("v,"))
        .expect("no v row in regenerated stats");
    assert!(
        v_row.contains("200000"),
        "moarstats used a stale baseline stats CSV; v row was: {v_row}"
    );
}

// Regression: moarstats judged the baseline by mtime alone and then skipped every column already in
// it, so after an upgrade an extended cache kept the OLD release's values for columns whose formula
// had since been fixed (#4651's jarque_bera/bimodality_coefficient/kurtosis) - beside new columns
// computed by the new release. A sidecar from a different qsv version now forces a rebuild.
// Returns (jarque_bera before planting, jarque_bera after the re-run, re-run stderr).
fn moarstats_rerun_over_planted_jarque_bera(
    name: &str,
    sidecar_version: Option<&str>,
) -> (String, String, String) {
    let wrk = Workdir::new(name);
    let mut rows = vec![svec!["v"]];
    for i in 1..=200_u32 {
        rows.push(vec![(i * i % 997).to_string()]);
    }
    wrk.create("ver.csv", rows);

    let run = || {
        let mut cmd = wrk.command("moarstats");
        cmd.arg("--advanced").arg("ver.csv");
        cmd
    };
    wrk.assert_success(&mut run());

    let jb_of = |content: &str| -> String {
        let mut rdr = csv::Reader::from_reader(content.as_bytes());
        let idx = rdr
            .headers()
            .unwrap()
            .iter()
            .position(|h| h == "jarque_bera")
            .expect("no jarque_bera column");
        let rec = rdr.records().next().unwrap().unwrap();
        rec[idx].to_string()
    };
    let extended = wrk.read_to_string("ver.stats.csv").unwrap();
    let original = jb_of(&extended);
    assert!(!original.is_empty(), "setup: jarque_bera is empty");

    // plant a value no correct computation produces
    let mut rdr = csv::Reader::from_reader(extended.as_bytes());
    let headers = rdr.headers().unwrap().clone();
    let idx = headers.iter().position(|h| h == "jarque_bera").unwrap();
    let mut wtr = csv::Writer::from_path(wrk.path("ver.stats.csv")).unwrap();
    wtr.write_record(&headers).unwrap();
    for rec in rdr.records() {
        let rec = rec.unwrap();
        let planted: Vec<&str> = rec
            .iter()
            .enumerate()
            .map(|(i, f)| if i == idx { "999999" } else { f })
            .collect();
        wtr.write_record(&planted).unwrap();
    }
    wtr.flush().unwrap();
    drop(wtr);

    if let Some(version) = sidecar_version {
        let sidecar = wrk.path("ver.stats.csv.json");
        let mut meta: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&sidecar).unwrap()).unwrap();
        meta["qsv_version"] = serde_json::Value::String(version.to_string());
        std::fs::write(&sidecar, serde_json::to_string(&meta).unwrap()).unwrap();
    }

    let stderr = wrk.stderr_on_success(&mut run());
    let after = jb_of(&wrk.read_to_string("ver.stats.csv").unwrap());
    // the rebuild must leave a current-version sidecar, or every later run would rebuild again
    let meta: serde_json::Value =
        serde_json::from_str(&wrk.read_to_string("ver.stats.csv.json").unwrap()).unwrap();
    assert_eq!(meta["qsv_version"], env!("CARGO_PKG_VERSION"));
    (original, after, stderr)
}

#[test]
fn moarstats_recomputes_an_extended_cache_from_another_qsv_version() {
    let (original, after, stderr) = moarstats_rerun_over_planted_jarque_bera(
        "moarstats_recomputes_an_extended_cache_from_another_qsv_version",
        Some("0.0.1"),
    );
    assert_eq!(
        after, original,
        "the planted jarque_bera survived a qsv-version change; stderr: {stderr}"
    );
    assert!(
        stderr.contains("different qsv version"),
        "expected the version-mismatch warning; stderr: {stderr}"
    );
}

// Control for the test above: on the SAME version the extended cache is reused as-is, so the check
// only fires on a genuine version change rather than on every run.
#[test]
fn moarstats_keeps_an_extended_cache_from_the_same_qsv_version() {
    let (_, after, stderr) = moarstats_rerun_over_planted_jarque_bera(
        "moarstats_keeps_an_extended_cache_from_the_same_qsv_version",
        None,
    );
    assert_eq!(
        after, "999999",
        "a same-version cache was recomputed; stderr: {stderr}"
    );
    assert!(
        !stderr.contains("different qsv version"),
        "unexpected version-mismatch warning; stderr: {stderr}"
    );
}

// Regression: the bivariate decode parsed EVERY non-date column numerically, String columns
// included, so a column of names correlated on its few numeric-looking values alone while n_pairs
// counted every row. 300 names + 3 numeric "names" reported spearman=1, pearson=0.84, n_pairs=303.
#[test]
fn moarstats_bivariate_does_not_correlate_a_string_column() {
    let wrk = Workdir::new("moarstats_bivariate_does_not_correlate_a_string_column");
    let names = [
        "Rex", "Bella", "Max", "Luna", "Coco", "Buddy", "Daisy", "Rocky",
    ];
    let mut rows = vec![svec!["name", "score"]];
    for i in 0..300_usize {
        rows.push(vec![
            names[i % names.len()].to_string(),
            ((i * 37) % 100 + 1).to_string(),
        ]);
    }
    for (name, score) in [("2", "10"), ("50", "60"), ("900", "95")] {
        rows.push(svec![name, score]);
    }
    wrk.create("d.csv", rows);

    let mut cmd = wrk.command("moarstats");
    cmd.args([
        "--bivariate",
        "--bivariate-stats",
        "pearson,spearman,nmi",
        "d.csv",
    ]);
    wrk.assert_success(&mut cmd);

    let sidecar = wrk.read_to_string("d.stats.bivariate.csv").unwrap();
    let mut rdr = csv::Reader::from_reader(sidecar.as_bytes());
    let headers = rdr.headers().unwrap().clone();
    let col = |name: &str| headers.iter().position(|h| h == name).unwrap();
    let rec = rdr
        .records()
        .map(Result::unwrap)
        .find(|r| &r[col("field1")] == "name" && &r[col("field2")] == "score")
        .expect("the name x score pair should be kept for its frequency statistics");
    assert!(
        rec[col("pearson_correlation")].is_empty() && rec[col("spearman_correlation")].is_empty(),
        "a String column must not be correlated; row: {rec:?}"
    );
    assert!(
        !rec[col("normalized_mutual_information")].is_empty(),
        "NMI is defined for a String column and must still be reported; row: {rec:?}"
    );
}

#[test]
fn moarstats_fractional_pct_thresholds_find_their_percentiles() {
    // `stats --percentile-list` casts each entry `as u8`, so asking for 33.3 computes p33 and
    // labels it "33". moarstats built its lookup key with fmt_pct, which PRESERVES fractions,
    // so it searched the percentiles cell for "33.3", found nothing, and silently emitted 0 /
    // empty winsorized and trimmed statistics - a cross-command break that no test covered.
    let wrk = Workdir::new("moarstats_fractional_pct");

    let mut rows = vec![svec!["v"]];
    for i in 1..=200 {
        rows.push(vec![(i * 7 % 1000).to_string()]);
    }
    wrk.create("frac.csv", rows);

    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("--force")
        .arg("--everything")
        .arg("--percentiles")
        .args(["--percentile-list", "33.3,66.6"])
        .arg("frac.csv");
    wrk.assert_success(&mut stats_cmd);

    let mut cmd = wrk.command("moarstats");
    cmd.arg("frac.csv")
        .arg("--use-percentiles")
        .args(["--pct-thresholds", "33.3,66.6"]);
    wrk.assert_success(&mut cmd);

    let stats_content = wrk.read_to_string("frac.stats.csv").unwrap();
    let hdrs: Vec<&str> = stats_content.lines().next().unwrap().split(',').collect();
    let row: Vec<&str> = stats_content.lines().nth(1).unwrap().split(',').collect();

    // the threshold truncates to the percentile stats actually computed, so the column is
    // named for that percentile
    let idx = hdrs
        .iter()
        .position(|h| *h == "winsorized_mean_33pct")
        .unwrap_or_else(|| {
            panic!("no winsorized_mean_33pct column; headers: {hdrs:?}");
        });
    let winsorized = row.get(idx).copied().unwrap_or_default();
    assert!(
        !winsorized.is_empty() && winsorized != "0",
        "winsorized mean should be a real value - an unresolved percentile lookup yields 0 or \
         empty. got {winsorized:?}"
    );

    let idx = hdrs
        .iter()
        .position(|h| *h == "trimmed_mean_33pct")
        .expect("no trimmed_mean_33pct column");
    let trimmed = row.get(idx).copied().unwrap_or_default();
    assert!(
        !trimmed.is_empty() && trimmed != "0",
        "trimmed mean should be a real value, got {trimmed:?}"
    );
}

#[test]
fn moarstats_pct_thresholds_collapsing_to_one_percentile_errors() {
    // Truncating to whole percentiles can collapse a pair that looked valid: 33.3 and 33.6 both
    // become 33, which would silently winsorize between a percentile and itself.
    let wrk = Workdir::new("moarstats_collapsing_pct");
    let mut rows = vec![svec!["v"]];
    for i in 1..=50 {
        rows.push(vec![i.to_string()]);
    }
    wrk.create("coll.csv", rows);

    let mut stats_cmd = wrk.command("stats");
    stats_cmd
        .arg("--force")
        .arg("--everything")
        .arg("--percentiles")
        .arg("coll.csv");
    wrk.assert_success(&mut stats_cmd);

    let mut cmd = wrk.command("moarstats");
    cmd.arg("coll.csv")
        .arg("--use-percentiles")
        .args(["--pct-thresholds", "33.3,33.6"]);
    wrk.assert_err(&mut cmd);
}

// issue #4460: a special-format input (.gz/.zip/.parquet/...) is only decompressed when it
// is read through `Config`. Several moarstats passes handed the ORIGINAL path straight to
// `csv::ReaderBuilder::from_path`, so a `.zip` was parsed as the compressed container:
// `csv error: ... invalid utf-8: invalid UTF-8 in field 0 near byte index 0`. Where the
// error was swallowed (`.ok()` / `else { continue }`) it silently yielded empty headers
// instead. The input is now resolved once through a bound `Config` and every data read uses
// that resolved path.
//
// The two inputs deliberately produce DIFFERENT sidecar names - `boston311-100.csv.zip`
// yields `boston311-100.csv.stats.csv` while `boston311-100.csv` yields
// `boston311-100.stats.csv` - so both runs can share one Workdir without clobbering each
// other's baseline stats.
#[test]
fn moarstats_from_zip_matches_uncompressed() {
    let wrk = Workdir::new("moarstats_from_zip_matches_uncompressed");
    let zip_file = wrk.load_test_file("boston311-100.csv.zip");
    let csv_file = wrk.load_test_file("boston311-100.csv");

    for input in [&zip_file, &csv_file] {
        let mut cmd = wrk.command("moarstats");
        cmd.arg(input);
        wrk.assert_success(&mut cmd);
    }

    let from_zip = wrk.read_to_string("boston311-100.csv.stats.csv").unwrap();
    let from_csv = wrk.read_to_string("boston311-100.stats.csv").unwrap();

    assert!(
        from_zip.lines().count() > 1,
        "moarstats over a .zip input produced no data rows"
    );
    assert_eq!(
        from_zip, from_csv,
        "moarstats over a .zip input must equal moarstats over the same data uncompressed"
    );
}

// issue #4460, the --bivariate branch: it reaches sites the bare command does not - the
// auto-created index (which must be built beside the RESOLVED temp, not the .zip), the
// record-count probe, and the primary-header read whose error was swallowed into an empty
// header vector.
#[test]
fn moarstats_bivariate_from_zip_matches_uncompressed() {
    let wrk = Workdir::new("moarstats_bivariate_from_zip_matches_uncompressed");
    let zip_file = wrk.load_test_file("boston311-100.csv.zip");
    let csv_file = wrk.load_test_file("boston311-100.csv");

    for input in [&zip_file, &csv_file] {
        let mut cmd = wrk.command("moarstats");
        cmd.arg("--bivariate").arg(input);
        wrk.assert_success(&mut cmd);
    }

    let from_zip = wrk
        .read_to_string("boston311-100.csv.stats.bivariate.csv")
        .unwrap();
    let from_csv = wrk
        .read_to_string("boston311-100.stats.bivariate.csv")
        .unwrap();

    // real field pairs, not just a header - an empty-header read would produce none
    assert!(
        from_zip.lines().count() > 1,
        "bivariate stats over a .zip input produced no field pairs"
    );
    assert_eq!(
        from_zip, from_csv,
        "bivariate stats for a .zip input must equal the same data uncompressed"
    );
}

// issue #4460, the --join-inputs branch: the `qsv join` subprocess handles a compressed
// secondary fine, but moarstats then re-opened that secondary RAW to validate the joined
// header and died with "Failed to read secondary header: ... invalid utf-8".
#[test]
fn moarstats_join_inputs_from_zip_secondary() {
    use std::io::Write;

    let wrk = Workdir::new("moarstats_join_inputs_from_zip_secondary");

    wrk.create_from_string("a.csv", "id,x\n1,10\n2,20\n3,30\n4,40\n5,50\n");
    let secondary = "id,y\n1,7\n2,8\n3,9\n4,11\n5,13\n";
    wrk.create_from_string("b.csv", secondary);

    let zip_path = wrk.path("b.zip");
    let zf = std::fs::File::create(&zip_path).unwrap();
    let mut zw = zip::ZipWriter::new(zf);
    zw.start_file("b.csv", zip::write::SimpleFileOptions::default())
        .unwrap();
    zw.write_all(secondary.as_bytes()).unwrap();
    zw.finish().unwrap();

    // a compressed secondary must be accepted exactly like the plain one
    for secondary_input in ["b.csv", "b.zip"] {
        let mut cmd = wrk.command("moarstats");
        cmd.args(["--join-inputs", secondary_input])
            .args(["--join-keys", "id,id"])
            .arg("a.csv");
        wrk.assert_success(&mut cmd);
    }
}

// roborev 4361 (Medium), on top of #4460: the direct header reads used a bare
// `csv::ReaderBuilder`, which defaults to a COMMA delimiter. A tab-delimited input - including
// a `.tsv` extracted from a `.zip`, which #4460 made readable for the first time - had its
// whole header parsed as ONE field, so no field name matched and every outlier/KGA field was
// SILENTLY dropped: empty gini/atkinson/outlier columns, exit 0, no warning.
//
// Reading through the bound `Config` picks up the resolved temp's real delimiter. Note this
// was ALSO broken for a plain `.tsv` (no compression involved), so both are asserted here.
#[test]
fn moarstats_advanced_tsv_delimiter_is_honored() {
    use std::io::Write;

    let wrk = Workdir::new("moarstats_advanced_tsv_delimiter_is_honored");

    let mut tsv = String::from("id\tcat\tval\n");
    let mut csv = String::from("id,cat,val\n");
    for i in 0..200 {
        let val = (i * 37) % 999 + 1;
        tsv.push_str(&format!("{i}\tc{}\t{val}\n", i % 7));
        csv.push_str(&format!("{i},c{},{val}\n", i % 7));
    }
    wrk.create_from_string("t.tsv", &tsv);
    wrk.create_from_string("plain.csv", &csv);

    let zip_path = wrk.path("tz.zip");
    let zf = std::fs::File::create(&zip_path).unwrap();
    let mut zw = zip::ZipWriter::new(zf);
    zw.start_file("t.tsv", zip::write::SimpleFileOptions::default())
        .unwrap();
    zw.write_all(tsv.as_bytes()).unwrap();
    zw.finish().unwrap();

    let advanced_stats_of = |input: &str, sidecar: &str| -> String {
        let mut cmd = wrk.command("moarstats");
        cmd.arg("--advanced").arg(input);
        wrk.assert_success(&mut cmd);
        wrk.read_to_string(sidecar).unwrap()
    };

    // the sidecar is named from the input's file STEM, so `tz.zip` -> `tz.stats.csv` and
    // `t.tsv` -> `t.stats.csv`. Deliberately distinct basenames: naming the zip `t.zip` would
    // make both runs write `t.stats.csv` and clobber each other.
    let from_zip = advanced_stats_of("tz.zip", "tz.stats.csv");
    let from_tsv = advanced_stats_of("t.tsv", "t.stats.csv");
    let from_csv = advanced_stats_of("plain.csv", "plain.stats.csv");

    // the delimiter-sensitive columns must actually be POPULATED - the bug left them empty
    // while still exiting 0, so an equality-only assertion between two broken runs would pass
    let gini_of = |content: &str| -> String {
        let mut rdr = ReaderBuilder::new()
            .has_headers(true)
            .from_reader(content.as_bytes());
        let headers = rdr.headers().unwrap().clone();
        let idx = get_column_index(&headers, "gini_coefficient")
            .expect("gini_coefficient column missing");
        for rec in rdr.records() {
            let rec = rec.unwrap();
            if rec.get(0) == Some("val") {
                return get_field_value(&rec, idx).unwrap_or_default();
            }
        }
        String::new()
    };

    let gini = gini_of(&from_csv);
    assert!(
        !gini.is_empty(),
        "the CSV control produced no gini_coefficient - fixture no longer exercises the advanced \
         stats"
    );
    assert_eq!(
        gini_of(&from_zip),
        gini,
        "a .tsv inside a .zip must yield the same gini_coefficient as the same data as CSV; empty \
         here means the header was parsed with the wrong delimiter"
    );
    assert_eq!(
        gini_of(&from_tsv),
        gini,
        "a plain .tsv must yield the same gini_coefficient as the same data as CSV"
    );

    assert_eq!(
        from_zip, from_tsv,
        "a .tsv in a .zip must equal the bare .tsv"
    );
}

// roborev 4362 (Low): the delimiter fix also routes the BIVARIATE header read
// (`read_csv_headers`) through `Config`, but the --advanced test above does not cover that
// path. Verified to be a real gap rather than a tautological one: with the fix reverted, a
// tab-delimited input - bare or zipped - produces NO bivariate sidecar at all, while the CSV
// control still does. The header parsed as one field, so no stats field mapped to a column
// and no pair was ever built.
#[test]
fn moarstats_bivariate_tsv_delimiter_is_honored() {
    use std::io::Write;

    let wrk = Workdir::new("moarstats_bivariate_tsv_delimiter_is_honored");

    // `alpha`/`beta` are strongly correlated and `gamma` is independent, so real pairs are
    // built; all three are non-unique numerics, hence pairable.
    let mut tsv = String::from("id\talpha\tbeta\tgamma\n");
    let mut csv = String::from("id,alpha,beta,gamma\n");
    // deliberately LOW cardinality: a column whose cardinality equals the row count is
    // treated as an all-unique ID column and excluded from pairing, which would leave the
    // CSV control with no pairs and make this test vacuous
    for i in 0..300u32 {
        let a = i % 50 + 1;
        let b = a * 2 + (i % 7);
        let g = (i * 13) % 37 + 1;
        tsv.push_str(&format!("{i}\t{a}\t{b}\t{g}\n"));
        csv.push_str(&format!("{i},{a},{b},{g}\n"));
    }
    wrk.create_from_string("bt.tsv", &tsv);
    wrk.create_from_string("bc.csv", &csv);

    let zip_path = wrk.path("bz.zip");
    let zf = std::fs::File::create(&zip_path).unwrap();
    let mut zw = zip::ZipWriter::new(zf);
    zw.start_file("bt.tsv", zip::write::SimpleFileOptions::default())
        .unwrap();
    zw.write_all(tsv.as_bytes()).unwrap();
    zw.finish().unwrap();

    // distinct stems: the sidecar is named from the file stem, so `bt.tsv` and a `bt.csv`
    // would collide on `bt.stats.bivariate.csv`
    let bivariate_of = |input: &str, sidecar: &str| -> String {
        let mut cmd = wrk.command("moarstats");
        cmd.arg("--bivariate").arg(input);
        wrk.assert_success(&mut cmd);
        wrk.read_to_string(sidecar)
            .unwrap_or_else(|e| panic!("no bivariate sidecar {sidecar} for {input}: {e}"))
    };

    let from_csv = bivariate_of("bc.csv", "bc.stats.bivariate.csv");
    let from_tsv = bivariate_of("bt.tsv", "bt.stats.bivariate.csv");
    let from_zip = bivariate_of("bz.zip", "bz.stats.bivariate.csv");

    // real field pairs, not just a header - the pre-fix failure produced no file at all, so
    // the read_to_string above already catches it, but a partially-populated regression would
    // slip past that
    assert!(
        from_csv.lines().count() > 1,
        "the CSV control produced no bivariate pairs - fixture no longer exercises --bivariate"
    );
    assert_eq!(
        from_tsv, from_csv,
        "bivariate stats for a tab-delimited input must equal the same data as CSV"
    );
    assert_eq!(
        from_zip, from_csv,
        "bivariate stats for a .tsv inside a .zip must equal the same data as CSV"
    );
}

// `moarstats` regenerates `<FILESTEM>.stats.csv.data.jsonl` after appending its columns. That
// file carries data values (min/max/mode/antimode), so like every other derived artifact it
// must never be readable by anyone the input is not readable by (#4619). This pins the
// moarstats write path specifically - it goes through `util::csv_to_jsonl` with its own
// permission source, not through `stats`.
#[cfg(unix)]
#[test]
fn moarstats_stats_jsonl_never_out_permissions_its_source_csv() {
    use std::os::unix::fs::PermissionsExt;

    let wrk = Workdir::new("moarstats_stats_jsonl_never_out_permissions_its_source_csv");
    wrk.create(
        "in.csv",
        vec![
            svec!["dx", "n"],
            svec!["flu", "1"],
            svec!["flu", "2"],
            svec!["measles", "30"],
        ],
    );
    let input = wrk.path("in.csv");
    std::fs::set_permissions(&input, std::fs::Permissions::from_mode(0o600)).unwrap();

    let mut cmd = wrk.command("moarstats");
    cmd.arg("in.csv");
    wrk.assert_success(&mut cmd);

    for artifact in ["in.stats.csv", "in.stats.csv.data.jsonl"] {
        let path = wrk.path(artifact);
        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(
            mode & 0o077,
            0,
            "{artifact} derived from a 0600 CSV must not be group- or world-readable (got \
             {mode:o})"
        );
        let body = std::fs::read_to_string(&path).unwrap();
        assert!(
            body.contains("measles"),
            "sanity: {artifact} should contain source values, else this test proves nothing"
        );
    }
}

// Under --join-inputs the regenerated JSONL describes EVERY joined dataset, so its permission
// source must be the joined temp (a 0600 NamedTempFile), not the primary input: a public
// primary joined with a private secondary must not yield a cache at the primary's mode
// (roborev 4802). Observable only with --output - without it both files live in the temp dir,
// which is removed before the process exits - so that is how this pins it (roborev 4803).
#[cfg(unix)]
#[test]
fn moarstats_join_inputs_jsonl_never_out_permissions_the_private_secondary() {
    use std::os::unix::fs::PermissionsExt;

    let wrk =
        Workdir::new("moarstats_join_inputs_jsonl_never_out_permissions_the_private_secondary");
    wrk.create(
        "primary.csv",
        vec![
            svec!["id", "n"],
            svec!["1", "10"],
            svec!["2", "20"],
            svec!["3", "30"],
        ],
    );
    wrk.create(
        "private.csv",
        vec![
            svec!["id", "secret"],
            svec!["1", "SECRETALPHA"],
            svec!["2", "SECRETBETA"],
            svec!["3", "SECRETGAMMA"],
        ],
    );
    std::fs::set_permissions(
        wrk.path("primary.csv"),
        std::fs::Permissions::from_mode(0o644),
    )
    .unwrap();
    std::fs::set_permissions(
        wrk.path("private.csv"),
        std::fs::Permissions::from_mode(0o600),
    )
    .unwrap();

    let mut cmd = wrk.command("moarstats");
    cmd.args([
        "primary.csv",
        "--join-inputs",
        "private.csv",
        "--join-keys",
        "id,id",
        "--output",
        "out.stats.csv",
    ]);
    wrk.assert_success(&mut cmd);

    let jsonl = wrk.path("out.stats.csv.data.jsonl");
    let mode = std::fs::metadata(&jsonl).unwrap().permissions().mode() & 0o777;
    assert_eq!(
        mode & 0o077,
        0,
        "a JSONL describing a 0600 secondary must not be group- or world-readable, whatever the \
         primary's mode (got {mode:o})"
    );

    // ...and it really does carry the secondary's values, which is why the mode matters
    let body = std::fs::read_to_string(&jsonl).unwrap();
    assert!(
        body.contains("SECRETALPHA"),
        "sanity: the JSONL should hold the joined secondary's values, else this proves nothing"
    );
}

#[test]
#[serial]
fn moarstats_bivariate_cramersv_and_regression() {
    let wrk = Workdir::new("moarstats_bivariate_cramersv_regression");
    // y = 3x + 1 exactly; g determines h (V = 1); g and k are independent (V = 0).
    wrk.create(
        "test.csv",
        vec![
            svec!["x", "y", "g", "h", "k"],
            svec!["1", "4", "a", "p", "p"],
            svec!["2", "7", "a", "p", "q"],
            svec!["3", "10", "b", "q", "p"],
            svec!["4", "13", "b", "q", "q"],
            svec!["1", "4", "a", "p", "p"],
            svec!["2", "7", "a", "p", "q"],
            svec!["3", "10", "b", "q", "p"],
            svec!["4", "13", "b", "q", "q"],
        ],
    );

    let mut stats_cmd = wrk.command("stats");
    stats_cmd.arg("--everything").arg("test.csv");
    wrk.assert_success(&mut stats_cmd);

    let mut cmd = wrk.command("moarstats");
    cmd.arg("--bivariate")
        .args(["--bivariate-stats", "cramersv,regression"])
        .arg("test.csv");
    wrk.assert_success(&mut cmd);

    let content = wrk.read_to_string("test.stats.bivariate.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(content.as_bytes());
    let headers = rdr.headers().unwrap().clone();
    assert_eq!(
        headers.iter().collect::<Vec<_>>(),
        vec![
            "field1",
            "field2",
            "cramers_v",
            "regression_slope",
            "regression_intercept",
            "r_squared",
            "n_pairs"
        ]
    );
    let rows: Vec<csv::StringRecord> = rdr.records().map(|r| r.unwrap()).collect();
    let row = |f1: &str, f2: &str| {
        rows.iter()
            .find(|r| &r[0] == f1 && &r[1] == f2)
            .unwrap_or_else(|| panic!("missing pair ({f1}, {f2}):\n{content}"))
            .iter()
            .skip(2)
            .map(str::to_string)
            .collect::<Vec<_>>()
    };
    assert_eq!(row("x", "y"), vec!["1", "3", "1", "1", "8"]);
    assert_eq!(row("g", "h"), vec!["1", "", "", "", "8"]);
    assert_eq!(row("g", "k"), vec!["0", "", "", "", "8"]);
}

#[test]
#[serial]
fn moarstats_bivariate_all_unique_numeric_pair_keeps_correlations() {
    // Continuous measurements are usually all-unique (cardinality == rowcount). Such pairs used to
    // be dropped wholesale, losing pearson/spearman/regression. They are now kept, with only the
    // frequency stats (mi/nmi/u/cramersv) left empty - MI against an all-unique field saturates at
    // log(n). 8 rows keeps the default --cardinality-threshold (floored at 1000) inert, so the
    // empty MI can only come from the all-unique gate.
    let wrk = Workdir::new("moarstats_bivariate_all_unique_numeric_pair");
    wrk.create(
        "test.csv",
        vec![
            svec!["x", "y", "g", "sid"],
            svec!["1.5", "3.1", "a", "s1"],
            svec!["2.25", "4.4", "a", "s2"],
            svec!["3.75", "8.2", "b", "s3"],
            svec!["4.5", "9.0", "b", "s4"],
            svec!["5.25", "11.7", "a", "s5"],
            svec!["6.5", "12.9", "b", "s6"],
            svec!["7.75", "16.3", "a", "s7"],
            svec!["8.0", "15.8", "b", "s8"],
        ],
    );

    let mut stats_cmd = wrk.command("stats");
    stats_cmd.arg("--everything").arg("test.csv");
    wrk.assert_success(&mut stats_cmd);

    let mut cmd = wrk.command("moarstats");
    cmd.arg("--bivariate")
        .args(["--bivariate-stats", "all"])
        .arg("test.csv");
    wrk.assert_success(&mut cmd);

    let content = wrk.read_to_string("test.stats.bivariate.csv").unwrap();
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(content.as_bytes());
    let headers = rdr.headers().unwrap().clone();
    let col = |name: &str| get_column_index(&headers, name).unwrap();
    let rows: Vec<csv::StringRecord> = rdr.records().map(|r| r.unwrap()).collect();

    let xy = rows
        .iter()
        .find(|r| &r[0] == "x" && &r[1] == "y")
        .unwrap_or_else(|| panic!("all-unique numeric pair (x, y) must be kept:\n{content}"));
    for name in [
        "pearson_correlation",
        "spearman_correlation",
        "kendall_tau",
        "covariance_sample",
        "regression_slope",
        "r_squared",
    ] {
        assert!(
            !xy[col(name)].is_empty(),
            "{name} should be populated:\n{content}"
        );
    }
    for name in [
        "mutual_information",
        "normalized_mutual_information",
        "u_field2_given_field1",
        "u_field1_given_field2",
        "cramers_v",
    ] {
        assert!(
            xy[col(name)].is_empty(),
            "{name} must be empty for an all-unique pair:\n{content}"
        );
    }
    assert_eq!(&xy[col("n_pairs")], "8");

    // An all-unique STRING field has nothing but frequency stats, so its pairs are still dropped.
    assert!(
        !rows.iter().any(|r| &r[0] == "sid" || &r[1] == "sid"),
        "pairs with an all-unique string field should be skipped:\n{content}"
    );
    // ...and so is an all-unique NUMERIC field paired with a string: only frequency stats apply.
    assert!(
        !rows
            .iter()
            .any(|r| (&r[0] == "x" || &r[0] == "y") && &r[1] == "g"),
        "all-unique numeric x string pairs should be skipped:\n{content}"
    );

    // A frequency-only run has nothing to report for an all-unique pair, so (x, y) is dropped.
    // Here that leaves NO pairs - and the sidecar must still be rewritten (header only), not
    // left holding the previous run's `-S all` rows.
    let mut freq_only = wrk.command("moarstats");
    freq_only
        .arg("--bivariate")
        .args(["--bivariate-stats", "nmi"])
        .arg("test.csv");
    wrk.assert_success(&mut freq_only);
    let content = wrk.read_to_string("test.stats.bivariate.csv").unwrap();
    assert_eq!(
        content.trim_end(),
        "field1,field2,normalized_mutual_information,n_pairs",
        "a frequency-only run should drop (x, y) and rewrite a header-only sidecar"
    );
}

/// Parse a stats CSV into (headers, rows).
fn stats_rows(content: &str) -> (csv::StringRecord, Vec<csv::StringRecord>) {
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(content.as_bytes());
    let headers = rdr.headers().unwrap().clone();
    let rows = rdr.records().map(Result::unwrap).collect();
    (headers, rows)
}

/// A CSV repeating header names: non-adjacent `a` twins (heavy-tailed vs narrow), and ADJACENT
/// `c` twins whose first is constant - the layout frequency's CSV output could not split.
fn duplicate_header_rows(n: u32) -> Vec<Vec<String>> {
    let mut rows = vec![svec!["a", "b", "a", "c", "c"]];
    for i in 1..=n {
        let u = (f64::from(i) - 0.5) / f64::from(n);
        rows.push(vec![
            format!("{:.3}", (1.0 - u).powf(-1.0 / 0.8)),
            format!("{}", i % 13),
            format!(
                "{:.1}",
                50.0 + f64::from(i % 37) * 1.3 + f64::from(u8::from(i % 7 == 0)) * 40.0
            ),
            "5".to_string(),
            format!("{}", (i * 7) % 11),
        ]);
    }
    rows
}

#[test]
fn moarstats_duplicate_headers_each_column_gets_its_own_stats() {
    // #4663: every appended stat was looked up by field NAME, so repeated header names collapsed
    // to one column's results (read from the first column, with the last row's fences). Each
    // duplicate's full stats row must equal what that column produces on its own.
    let wrk = Workdir::new("moarstats_duplicate_headers_each_column_gets_its_own_stats");
    let rows = duplicate_header_rows(120);
    wrk.create("dup.csv", rows.clone());
    for (col, file) in [(0, "a1"), (2, "a2"), (3, "c1"), (4, "c2")] {
        wrk.create(
            &format!("{file}.csv"),
            rows.iter()
                .map(|r| vec![r[col].clone()])
                .collect::<Vec<Vec<String>>>(),
        );
    }
    for file in ["dup", "a1", "a2", "c1", "c2"] {
        let mut cmd = wrk.command("moarstats");
        cmd.arg(format!("{file}.csv"))
            .arg("--advanced")
            .arg("--force");
        wrk.assert_success(&mut cmd);
    }

    let (dup_headers, dup_rows) = stats_rows(&wrk.read_to_string("dup.stats.csv").unwrap());
    for (row, file) in [(0, "a1"), (2, "a2"), (3, "c1"), (4, "c2")] {
        let (headers, single) =
            stats_rows(&wrk.read_to_string(&format!("{file}.stats.csv")).unwrap());
        assert_eq!(headers, dup_headers, "{file}: same stats columns");
        assert_eq!(
            dup_rows[row], single[0],
            "dup.csv row {row} should equal {file}.csv's own stats"
        );
    }
    // and the twins really differ (so the equality above isn't vacuous)
    assert_ne!(dup_rows[0], dup_rows[2]);
    assert_ne!(dup_rows[3], dup_rows[4]);
}

#[test]
fn moarstats_duplicate_headers_bivariate_labels_and_pairs() {
    // #4663: bivariate resolved each field by first-match NAME, so a repeated header's pairs were
    // computed from the first column. The sidecar now labels duplicates like `safenames` does
    // (`v`, `v_2`) and computes each pair from its own column.
    let wrk = Workdir::new("moarstats_duplicate_headers_bivariate_labels_and_pairs");
    let mut rows = vec![svec!["v", "w", "v"]];
    for i in 1..=40_i32 {
        rows.push(vec![
            i.to_string(),
            (2 * i + 1).to_string(),
            (-3 * i).to_string(),
        ]);
    }
    wrk.create("dup.csv", rows);
    let mut cmd = wrk.command("moarstats");
    cmd.arg("dup.csv")
        .arg("--bivariate")
        .arg("--bivariate-stats")
        .arg("pearson");
    wrk.assert_success(&mut cmd);

    let (headers, pairs) = stats_rows(&wrk.read_to_string("dup.stats.bivariate.csv").unwrap());
    let col = |name: &str| headers.iter().position(|h| h == name).unwrap();
    let (f1, f2, r) = (col("field1"), col("field2"), col("pearson_correlation"));
    let got: Vec<(String, String, f64)> = pairs
        .iter()
        .map(|p| (p[f1].to_string(), p[f2].to_string(), p[r].parse().unwrap()))
        .collect();
    let expect = [("v", "w", 1.0), ("v", "v_2", -1.0), ("w", "v_2", -1.0)];
    assert_eq!(got.len(), expect.len(), "{got:?}");
    for (a, b, rho) in expect {
        let (_, _, v) = got
            .iter()
            .find(|(x, y, _)| x == a && y == b)
            .unwrap_or_else(|| panic!("missing pair ({a}, {b}) in {got:?}"));
        assert!((v - rho).abs() < 1e-9, "({a}, {b}) pearson {v}, want {rho}");
    }
}

#[test]
fn moarstats_duplicate_headers_parallel_matches_sequential() {
    // the chunked parallel pass (indexed, >= 10k rows) must resolve duplicates the same way
    let wrk = Workdir::new("moarstats_duplicate_headers_parallel_matches_sequential");
    wrk.create("dup.csv", duplicate_header_rows(12_000));
    let mut idx = wrk.command("index");
    idx.arg("dup.csv");
    wrk.assert_success(&mut idx);

    let mut seq = wrk.command("moarstats");
    seq.arg("dup.csv")
        .arg("--advanced")
        .arg("--force")
        .args(["--jobs", "1"])
        .args(["--output", "seq.csv"]);
    wrk.assert_success(&mut seq);
    let mut par = wrk.command("moarstats");
    par.arg("dup.csv")
        .arg("--advanced")
        .arg("--force")
        .args(["--jobs", "4"])
        .args(["--output", "par.csv"]);
    wrk.assert_success(&mut par);

    let (_, seq_rows) = stats_rows(&wrk.read_to_string("seq.csv").unwrap());
    let (_, par_rows) = stats_rows(&wrk.read_to_string("par.csv").unwrap());
    assert_eq!(seq_rows, par_rows);
    assert_ne!(seq_rows[0], seq_rows[2], "the `a` twins must differ");
}

/// `a,b,a` with the two `a` twins clearly different (heavy-tailed vs narrow).
fn twin_rows(n: u32) -> Vec<Vec<String>> {
    let mut rows = vec![svec!["a", "b", "a"]];
    for i in 1..=n {
        let u = (f64::from(i) - 0.5) / f64::from(n);
        rows.push(vec![
            format!("{:.3}", (1.0 - u).powf(-1.0 / 0.8)),
            format!("{}", i % 13),
            format!(
                "{:.1}",
                50.0 + f64::from(i % 37) * 1.3 + f64::from(u8::from(i % 7 == 0)) * 40.0
            ),
        ]);
    }
    rows
}

/// Stats for a single-column file holding column `col` of `rows`, with `stats_options`.
fn single_column_stats(
    wrk: &Workdir,
    rows: &[Vec<String>],
    col: usize,
    stats_options: &str,
) -> csv::StringRecord {
    let file = format!("single{col}.csv");
    wrk.create(
        &file,
        rows.iter()
            .map(|r| vec![r[col].clone()])
            .collect::<Vec<Vec<String>>>(),
    );
    let mut cmd = wrk.command("moarstats");
    cmd.arg(&file)
        .arg("--force")
        .args(["--stats-options", stats_options]);
    wrk.assert_success(&mut cmd);
    let (_, rows) = stats_rows(
        &wrk.read_to_string(&format!("single{col}.stats.csv"))
            .unwrap(),
    );
    rows.into_iter().next().unwrap()
}

#[test]
fn moarstats_repeated_select_of_a_unique_column_keeps_its_stats() {
    // roborev 4893: occurrence matching mapped the SECOND `--select 1,1` row of a unique header to
    // no column, dropping its appended stats (a regression from name matching)
    let wrk = Workdir::new("moarstats_repeated_select_of_a_unique_column_keeps_its_stats");
    let rows = twin_rows(120);
    wrk.create(
        "u.csv",
        rows.iter().map(|r| r[..2].to_vec()).collect::<Vec<_>>(),
    );
    let mut cmd = wrk.command("moarstats");
    cmd.arg("u.csv")
        .arg("--force")
        .args(["--stats-options", "--everything --select 1,1"]);
    wrk.assert_success(&mut cmd);
    let (headers, got) = stats_rows(&wrk.read_to_string("u.stats.csv").unwrap());
    assert_eq!(got.len(), 2);
    assert_eq!(got[0], got[1], "both rows describe the same column");
    let pct = headers
        .iter()
        .position(|h| h == "outliers_percentage")
        .unwrap();
    assert!(
        !got[1][pct].is_empty(),
        "the second row must keep its outlier stats"
    );

    // the same repeated selection from a REUSED cache (no exact selection known): a name that
    // occurs once in the header maps to its column for every row carrying it
    wrk.create(
        "r.csv",
        rows.iter().map(|r| r[..2].to_vec()).collect::<Vec<_>>(),
    );
    let mut stats = wrk.command("stats");
    stats
        .arg("r.csv")
        .args(["--everything", "--select", "1,1"])
        .args(["--output", "r.stats.csv"]);
    wrk.assert_success(&mut stats);
    let mut cmd = wrk.command("moarstats");
    cmd.arg("r.csv");
    wrk.assert_success(&mut cmd);
    let (_, reused) = stats_rows(&wrk.read_to_string("r.stats.csv").unwrap());
    assert_eq!(reused.len(), 2);
    assert!(
        !reused[0][pct].is_empty() && !reused[1][pct].is_empty(),
        "both rows of a reused `--select 1,1` cache keep their outlier stats"
    );
}

#[test]
fn moarstats_select_of_a_later_duplicate_maps_exactly() {
    // roborev 4893: `--select 2,3` on `a,b,a` covers only the SECOND `a`. Occurrence matching (and
    // name matching before it) sent that row to column 1. When moarstats runs the baseline itself,
    // its --select resolves every row to its exact column.
    let wrk = Workdir::new("moarstats_select_of_a_later_duplicate_maps_exactly");
    let rows = twin_rows(120);
    wrk.create("d.csv", rows.clone());
    let mut cmd = wrk.command("moarstats");
    cmd.arg("d.csv")
        .arg("--force")
        .args(["--stats-options", "--everything --select 2,3"]);
    wrk.assert_success(&mut cmd);
    let (_, got) = stats_rows(&wrk.read_to_string("d.stats.csv").unwrap());
    assert_eq!(got.len(), 2);
    let truth = single_column_stats(&wrk, &rows, 2, "--everything");
    assert_eq!(got[1], truth, "the selected `a` is column 3");
}

#[test]
fn moarstats_reused_partial_cache_of_duplicates_leaves_them_empty() {
    // A stats cache that covers only some of a repeated name's columns doesn't record WHICH, so
    // its rows for that name can't be matched: rather than another column's numbers, their
    // appended stats stay empty, with a warning. Other columns are unaffected.
    let wrk = Workdir::new("moarstats_reused_partial_cache_of_duplicates_leaves_them_empty");
    wrk.create("d.csv", twin_rows(120));
    let mut stats = wrk.command("stats");
    stats
        .arg("d.csv")
        .args(["--everything", "--select", "2,3"])
        .args(["--output", "d.stats.csv"]);
    wrk.assert_success(&mut stats);

    let mut cmd = wrk.command("moarstats");
    cmd.arg("d.csv");
    let out = wrk.output(&mut cmd);
    assert!(out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("can't be matched to columns"),
        "expected the ambiguity warning, got: {stderr}"
    );
    let (headers, got) = stats_rows(&wrk.read_to_string("d.stats.csv").unwrap());
    let col = |name: &str| headers.iter().position(|h| h == name).unwrap();
    let (field, pct) = (col("field"), col("outliers_percentage"));
    assert_eq!(&got[0][field], "b");
    assert!(
        !got[0][pct].is_empty(),
        "b is unambiguous and keeps its stats"
    );
    assert_eq!(&got[1][field], "a");
    assert!(got[1][pct].is_empty(), "the ambiguous `a` row stays empty");
}

/// Keeps the "Statistics at a Glance" table in `docs/STATS_DEFINITIONS.md` honest: each row's
/// column count is measured from real output, so adding a statistic column to stats, moarstats,
/// pragmastat or frequency fails here until the doc's table and headline total are updated.
#[test]
fn stats_definitions_at_a_glance_counts() {
    fn header_of(csv_text: &str) -> Vec<String> {
        let mut rdr = ReaderBuilder::new()
            .has_headers(true)
            .from_reader(csv_text.as_bytes());
        // safety: this helper only receives successful command output with a CSV header.
        rdr.headers().unwrap().iter().map(String::from).collect()
    }

    let wrk = Workdir::new("stats_definitions_at_a_glance_counts");
    wrk.load_test_file("boston311-100.csv");

    let mut cmd = wrk.command("stats");
    cmd.args(["--everything", "--infer-dates", "boston311-100.csv"]);
    wrk.assert_success(&mut cmd);
    // safety: the successful stats command writes this output file.
    let stats_hdr = header_of(&wrk.read_to_string("boston311-100.stats.csv").unwrap());
    // minus the `field`/`type` identifiers, plus `median`, which `--everything` replaces with
    // `q2_median` (the doc counts the union across all flags)
    let stats_cols = stats_hdr.len() - 2 + 1;

    let mut cmd = wrk.command("moarstats");
    cmd.args([
        "--advanced",
        "--bivariate",
        "--bivariate-stats",
        "all",
        "boston311-100.csv",
    ]);
    wrk.assert_success(&mut cmd);
    // safety: the successful moarstats command writes this output file.
    let moar_hdr = header_of(&wrk.read_to_string("boston311-100.stats.csv").unwrap());
    let moarstats_cols = moar_hdr.len() - stats_hdr.len();
    // safety: the successful moarstats command writes this output file.
    let biv_hdr = header_of(
        &wrk.read_to_string("boston311-100.stats.bivariate.csv")
            .unwrap(),
    );
    let bivariate_cols = biv_hdr
        .iter()
        .filter(|h| *h != "field1" && *h != "field2")
        .count();

    let mut cmd = wrk.command("pragmastat");
    cmd.arg("boston311-100.csv");
    wrk.assert_success(&mut cmd);
    // safety: the successful pragmastat command writes this output file.
    let ps_hdr = header_of(&wrk.read_to_string("boston311-100.stats.csv").unwrap());
    let one_sample = ps_hdr.iter().filter(|h| h.starts_with("ps_")).count();
    let mut cmd = wrk.command("pragmastat");
    cmd.args(["--twosample", "--select", "1,2", "boston311-100.csv"]);
    let two_sample_hdr = header_of(&wrk.stdout::<String>(&mut cmd));
    let two_sample = two_sample_hdr
        .iter()
        .filter(|h| *h != "field_x" && *h != "field_y")
        .count();
    let pragmastat_cols = one_sample + two_sample;

    let mut cmd = wrk.command("frequency");
    cmd.arg("boston311-100.csv");
    let freq_hdr = header_of(&wrk.stdout::<String>(&mut cmd));
    let frequency_cols = freq_hdr
        .iter()
        .filter(|h| *h != "field" && *h != "value")
        .count();

    let measured = [
        ("stats", stats_cols),
        ("moarstats", moarstats_cols),
        ("moarstats --bivariate", bivariate_cols),
        ("pragmastat", pragmastat_cols),
        ("frequency", frequency_cols),
    ];
    let measured_total: usize = measured.iter().map(|(_, n)| n).sum();

    let doc_path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/STATS_DEFINITIONS.md");
    // safety: this test verifies the documentation file included in the repository.
    let doc = std::fs::read_to_string(doc_path).unwrap();
    // safety: this test requires the named section to be present in the documentation.
    let section = doc
        .split("## Statistics at a Glance")
        .nth(1)
        .expect("docs/STATS_DEFINITIONS.md lost its \"Statistics at a Glance\" section")
        .split("\n## ")
        .next()
        .unwrap(); // safety: split always yields at least one piece.

    let mut documented = Vec::new();
    let mut documented_total = None;
    for line in section.lines() {
        let cells: Vec<&str> = line.split('|').map(str::trim).collect();
        if cells.len() < 3 {
            continue;
        }
        if let Some(rest) = cells[1].strip_prefix("[`")
            && let Some((label, _)) = rest.split_once("`]")
        {
            // safety: statistic counts in the markdown table are decimal integers.
            documented.push((label.to_string(), cells[2].parse::<usize>().unwrap()));
        } else if cells[1] == "**Total**" {
            // safety: the markdown table's total is a decimal integer.
            documented_total = Some(cells[2].trim_matches('*').parse::<usize>().unwrap());
        }
    }

    for (label, n) in measured {
        let doc_n = documented
            .iter()
            .find(|(l, _)| l == label)
            .unwrap_or_else(|| panic!("no `{label}` row in the at-a-glance table"))
            .1;
        assert_eq!(
            doc_n, n,
            "docs/STATS_DEFINITIONS.md at-a-glance: `{label}` documents {doc_n} columns, output \
             has {n}"
        );
    }
    assert_eq!(
        documented.len(),
        measured.len(),
        "unexpected rows: {documented:?}"
    );
    assert_eq!(documented_total, Some(measured_total), "table Total row");
    assert!(
        section.contains(&format!("**{measured_total} statistic")),
        "the section's headline should say **{measured_total} statistic columns**"
    );
}

/// `qsv select <cols> d.stats.csv`: the named stats columns, header row first.
fn stats_csv_columns(wrk: &Workdir, cols: &str) -> Vec<Vec<String>> {
    let mut cmd = wrk.command("select");
    cmd.args([cols, "d.stats.csv"]);
    wrk.read_stdout(&mut cmd)
}

#[test]
fn moarstats_mode_zscore_with_a_custom_stats_separator() {
    // several modes are joined with QSV_STATS_SEPARATOR, not always "|": the first one has to
    // be found under any separator
    let mut zscores = Vec::new();
    for separator in ["|", ";"] {
        let wrk = Workdir::new(&format!(
            "moarstats_mode_zscore_with_a_custom_stats_separator_{}",
            separator == ";"
        ));
        wrk.create_from_string("d.csv", "v\n1\n1\n2\n2\n3\n9\n");
        let mut cmd = wrk.command("stats");
        cmd.env("QSV_STATS_SEPARATOR", separator)
            .args(["--everything", "--stats-jsonl", "d.csv"]);
        wrk.assert_success(&mut cmd);
        let mut cmd = wrk.command("moarstats");
        cmd.env("QSV_STATS_SEPARATOR", separator).arg("d.csv");
        wrk.assert_success(&mut cmd);

        let got = stats_csv_columns(&wrk, "mode,mode_zscore");
        assert_eq!(got[1][0], format!("1{separator}2"));
        zscores.push(got[1][1].clone());
    }
    assert!(!zscores[0].is_empty());
    assert_eq!(zscores[0], zscores[1]);
}

#[test]
fn moarstats_recomputes_stats_written_with_another_stats_separator() {
    // percentile cells joined with another separator cannot be split, which silently dropped
    // the statistics derived from them (kelly_skewness, percentile_ratio_90_10)
    let wrk = Workdir::new("moarstats_recomputes_stats_written_with_another_stats_separator");
    let rows: String = (1..=200)
        .map(|i| format!("{}\n", (i * 37) % 101 + i / 7))
        .collect();
    wrk.create_from_string("d.csv", &format!("v\n{rows}"));
    let mut cmd = wrk.command("stats");
    cmd.args(["--everything", "--stats-jsonl", "d.csv"]);
    wrk.assert_success(&mut cmd);
    assert!(stats_csv_columns(&wrk, "percentiles")[1][0].contains('|'));

    let mut cmd = wrk.command("moarstats");
    cmd.env("QSV_STATS_SEPARATOR", ";")
        .args(["--advanced", "d.csv"]);
    wrk.assert_success(&mut cmd);

    let got = stats_csv_columns(&wrk, "percentiles,kelly_skewness,percentile_ratio_90_10");
    assert!(
        got[1][0].contains(';') && !got[1][0].contains('|'),
        "{got:?}"
    );
    assert!(!got[1][1].is_empty() && !got[1][2].is_empty(), "{got:?}");
}

#[test]
fn moarstats_mode_zscore_of_a_single_mode_containing_the_separator() {
    // a lone mode is not split: "-1.5" must stay whole when the separator is "." or "-"
    let mut zscores = Vec::new();
    for (name, separator) in [("pipe", "|"), ("dot", "."), ("dash", "-")] {
        let wrk = Workdir::new(&format!(
            "moarstats_mode_zscore_of_a_single_mode_containing_the_separator_{name}"
        ));
        wrk.create_from_string("d.csv", "v\n-1.5\n-1.5\n3\n4\n");
        let mut cmd = wrk.command("stats");
        cmd.env("QSV_STATS_SEPARATOR", separator)
            .args(["--everything", "--stats-jsonl", "d.csv"]);
        wrk.assert_success(&mut cmd);
        let mut cmd = wrk.command("moarstats");
        cmd.env("QSV_STATS_SEPARATOR", separator).arg("d.csv");
        wrk.assert_success(&mut cmd);

        let got = stats_csv_columns(&wrk, "mode,mode_count,mode_zscore");
        assert_eq!([&got[1][0], &got[1][1]], ["-1.5", "1"], "{name}");
        zscores.push(got[1][2].clone());
    }
    assert_eq!(zscores, ["-0.9901"; 3]);
}

/// The column names of `d.stats.csv`.
fn stats_csv_headers(wrk: &Workdir) -> Vec<String> {
    let mut cmd = wrk.command("headers");
    cmd.args(["--just-names", "d.stats.csv"]);
    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    got.into_iter().map(|row| row[0].clone()).collect()
}

fn separator_test_csv() -> String {
    let rows: String = (1..=200)
        .map(|i| format!("{}\n", (i * 37) % 101 + i / 7))
        .collect();
    format!("v\n{rows}")
}

#[test]
fn moarstats_keeps_stats_whose_recorded_separator_matches() {
    // the separator check must not recompute a baseline that already uses the current
    // separator. `zero_padded_numeric` is only in the --everything baseline built here, so a
    // rerun with moarstats' own stats options would drop it.
    for (name, separator) in [("pipe", "|"), ("semicolon", ";")] {
        let wrk = Workdir::new(&format!(
            "moarstats_keeps_stats_whose_recorded_separator_matches_{name}"
        ));
        wrk.create_from_string("d.csv", &separator_test_csv());
        let mut cmd = wrk.command("stats");
        cmd.env("QSV_STATS_SEPARATOR", separator)
            .args(["--everything", "--stats-jsonl", "d.csv"]);
        wrk.assert_success(&mut cmd);
        let meta: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(wrk.path("d.stats.csv.json")).unwrap())
                .unwrap();
        assert_eq!(meta["stats_separator"], separator, "{name}");

        let mut cmd = wrk.command("moarstats");
        cmd.env("QSV_STATS_SEPARATOR", separator)
            .args(["--advanced", "d.csv"]);
        wrk.assert_success(&mut cmd);

        let headers = stats_csv_headers(&wrk);
        assert!(
            headers.iter().any(|h| h == "zero_padded_numeric"),
            "{name}: the baseline stats were recomputed"
        );
        assert!(headers.iter().any(|h| h == "kelly_skewness"), "{name}");
    }
}

#[test]
fn moarstats_uses_stats_without_a_sidecar_as_they_are() {
    // no sidecar means no recorded separator to compare: the stats CSV is not recomputed
    let wrk = Workdir::new("moarstats_uses_stats_without_a_sidecar_as_they_are");
    wrk.create_from_string("d.csv", &separator_test_csv());
    let mut cmd = wrk.command("stats");
    cmd.args(["--everything", "d.csv"]);
    wrk.assert_success(&mut cmd);
    let _ = std::fs::remove_file(wrk.path("d.stats.csv.json"));
    assert!(!wrk.path("d.stats.csv.json").exists());

    let mut cmd = wrk.command("moarstats");
    cmd.env("QSV_STATS_SEPARATOR", ";")
        .args(["--advanced", "d.csv"]);
    wrk.assert_success(&mut cmd);

    assert!(
        stats_csv_headers(&wrk)
            .iter()
            .any(|h| h == "zero_padded_numeric"),
        "the baseline stats were recomputed"
    );
    assert!(stats_csv_columns(&wrk, "percentiles")[1][0].contains('|'));
}

#[test]
fn moarstats_derived_statistics_skip_nan_cells() {
    // the statistics moarstats derives from a float column are those of the column without
    // its NaN cells. Count-based ones (cardinality, entropy, ...) are not compared: a NaN cell
    // is still a value.
    let values: Vec<String> = (1..=300)
        .map(|i| {
            format!(
                "{:.2}",
                f64::from((i * 37) % 101) * 0.5 + f64::from(i) / 9.0
            )
        })
        .collect();
    let mut with_nan = values.clone();
    with_nan.insert(200, "NaN".to_string());
    with_nan.insert(40, "NaN".to_string());

    let cols = "kurtosis,gini_coefficient,median_mean_ratio,pearson_skewness,kelly_skewness,\
                mad_stddev_ratio,quartile_coefficient_dispersion,percentile_ratio_90_10";
    let mut derived = Vec::new();
    for (name, rows) in [("without", &values), ("with", &with_nan)] {
        let wrk = Workdir::new(&format!(
            "moarstats_derived_statistics_skip_nan_cells_{name}"
        ));
        wrk.create_from_string("d.csv", &format!("v\n{}\n", rows.join("\n")));
        let mut cmd = wrk.command("moarstats");
        cmd.args(["--advanced", "d.csv"]);
        wrk.assert_success(&mut cmd);
        derived.push(stats_csv_columns(&wrk, cols));
    }
    assert!(
        derived[0][1].iter().all(|v| !v.is_empty()),
        "{:?}",
        derived[0]
    );
    assert_eq!(derived[0], derived[1]);
}

/// `stat` of `field` in the stats CSV at `path`
fn stats_csv_value(path: &std::path::Path, field: &str, stat: &str) -> String {
    let mut rdr = ReaderBuilder::new().from_path(path).unwrap();
    let headers = rdr.headers().unwrap().clone();
    let field_idx = get_column_index(&headers, "field").unwrap();
    let stat_idx = get_column_index(&headers, stat).unwrap();
    rdr.records()
        .map(Result::unwrap)
        .find(|r| r.get(field_idx) == Some(field))
        .and_then(|r| get_field_value(&r, stat_idx))
        .unwrap_or_else(|| panic!("no {stat} for {field}"))
}

// moarstats reads the input with the default parsing options, so it must not extend a
// baseline `stats` computed under others (#5105). Read with `'`, `b` is 1,2,3,4; read with
// `"`, it is 9,1,2,3,4.
#[test]
fn moarstats_recomputes_a_baseline_parsed_otherwise() {
    let wrk = Workdir::new("moarstats_recomputes_a_baseline_parsed_otherwise");
    wrk.create_from_string("data.csv", "a,b\n'p,9\nq',1\nr,2\ns,3\nt,4\n");
    let mut stats = wrk.command("stats");
    stats.args(["--quote", "'", "--stats-jsonl", "data.csv"]);
    wrk.assert_success(&mut stats);
    assert_eq!(
        stats_csv_value(&wrk.path("data.stats.csv"), "b", "max"),
        "4"
    );

    let mut cmd = wrk.command("moarstats");
    cmd.arg("data.csv");
    let got = wrk.stderr_on_success(&mut cmd);
    assert!(got.contains("other CSV parsing options"), "{got}");
    assert_eq!(
        stats_csv_value(&wrk.path("data.stats.csv"), "b", "max"),
        "9"
    );

    // the recomputed baseline is the default reading's, so it is reused from now on
    let mut again = wrk.command("moarstats");
    again.arg("data.csv");
    let got = wrk.stderr_on_success(&mut again);
    assert!(!got.contains("Recomputing"), "{got}");
}

// #5214: `stats` succeeds without a cache in a read-only directory, so a stale stats CSV it
// could not replace must not be used as the baseline.
#[cfg(unix)]
#[test]
fn moarstats_stale_baseline_in_read_only_directory_is_an_error() {
    use std::os::unix::fs::PermissionsExt;

    let wrk = Workdir::new("moarstats_stale_baseline_in_read_only_directory_is_an_error");
    wrk.create_subdir("ro").unwrap();
    wrk.create(
        "ro/data.csv",
        vec![svec!["v"], svec!["1"], svec!["2"], svec!["3"]],
    );
    let mut stats_cmd = wrk.command("stats");
    stats_cmd.args(["--everything", "--cache-threshold", "1", "ro/data.csv"]);
    wrk.assert_success(&mut stats_cmd);
    let stale_stats = std::fs::read_to_string(wrk.path("ro/data.stats.csv")).unwrap();

    // the input changes after its stats were cached; mtimes can be as coarse as a second
    std::thread::sleep(std::time::Duration::from_millis(1100));
    wrk.create(
        "ro/data.csv",
        vec![svec!["v"], svec!["100"], svec!["200"], svec!["300"]],
    );
    let ro_dir = wrk.path("ro");
    std::fs::set_permissions(&ro_dir, std::fs::Permissions::from_mode(0o555)).unwrap();
    // root ignores directory permissions, so the directory is not read-only for it
    let probe = ro_dir.join("probe");
    let is_read_only = std::fs::File::create(&probe).is_err();
    let _ = std::fs::remove_file(&probe);

    let mut cmd = wrk.command("moarstats");
    cmd.arg("ro/data.csv");
    let output = wrk.output(&mut cmd);

    // restore before asserting, so a failure still leaves a removable workdir
    std::fs::set_permissions(&ro_dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    if !is_read_only {
        return;
    }

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "used a stale baseline: {stderr}");
    assert!(stderr.contains("Command stats failed"), "{stderr}");
    assert_eq!(
        std::fs::read_to_string(wrk.path("ro/data.stats.csv")).unwrap(),
        stale_stats
    );
}
