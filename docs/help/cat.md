# cat

> Concatenate CSV files by row or by column.

**[Table of Contents](TableOfContents.md)** | **Source: [src/cmd/cat.rs](https://github.com/dathere/qsv/blob/master/src/cmd/cat.rs)** | [🗄️](TableOfContents.md#legend "Extended input support.")

<a name="nav"></a>
[Description](#description) | [Examples](#examples) | [Usage](#usage) | [Arguments](#arguments) | [Columns Option](#columns-option) | [Rows And Rowskey Option](#rows-and-rowskey-option) | [Rowskey Options](#rowskey-options) | [Common Options](#common-options)

<a name="description"></a>

## Description [↩](#nav)

Concatenate CSV files by row or by column.

When concatenating by column, the columns will be written in the same order as
the inputs given. The number of rows in the result is always equivalent to
the minimum number of rows across all given CSV data. (This behavior can be
reversed with the '--pad' flag.)

Concatenating by rows can be done in two ways:  

'rows' subcommand:  
All CSV data must have the same number of columns (unless --flexible is enabled)
and in the same order.
If you need to rearrange the columns or fix the lengths of records, use the
'select' or 'fixlengths' commands. Also, only the headers of the *first* CSV
data given are used. Headers in subsequent inputs are ignored. (This behavior
can be disabled with --no-headers.)

'rowskey' subcommand:  
CSV data can have different numbers of columns and in different orders. All
columns are written in insertion order. If a column is missing in a row, an
empty field is written. If a column is missing in the header, an empty field
is written for all rows. Empty fields beyond a file's header are ignored.
A non-empty field beyond the header causes an error unless --flexible
is used to discard it.


<a name="examples"></a>

## Examples [↩](#nav)

> Concatenate CSV files by rows:

```console
qsv cat rows file1.csv file2.csv -o combined.csv
```

> Concatenate CSV files by rows, adding a grouping column with the filename:

```console
qsv cat rowskey --group fname --group-name source_file file1.csv file2.csv -o combined_with_keys.csv
```

> Concatenate CSV files by columns:

```console
qsv cat columns file1.csv file2.csv -o combined_columns.csv
```

> Concatenate all CSV files in a directory by rows:

```console
qsv cat rows path/to/csv_directory -o combined.csv
```

> Concatenate all CSV files listed in a .infile-list file by rows:

```console
qsv cat rows path/to/files_to_combine.infile-list -o combined.csv
```

For more examples, see [tests](https://github.com/dathere/qsv/blob/master/tests/test_cat.rs).

See also <https://github.com/dathere/qsv/wiki/Transform-and-Reshape#cat>

<a name="usage"></a>

## Usage [↩](#nav)

```console
qsv cat rows    [options] [<input>...]
qsv cat rowskey [options] [<input>...]
qsv cat columns [options] [<input>...]
qsv cat --help
```

<a name="arguments"></a>

## Arguments [↩](#nav)

| Argument&nbsp; | Description |
|----------|-------------|
| &nbsp;`<input>`&nbsp; | The CSV file(s) to read. Use '-' for standard input. If input is a directory, all files in the directory will be read as input. If the input is a file with a '.infile-list' extension, the file will be read as a list of input files. If the input are snappy-compressed files(s), it will be decompressed automatically. |

<a name="columns-option"></a>

## Columns Option [↩](#nav)

| &nbsp;&nbsp;&nbsp;&nbsp;&nbsp;Option&nbsp;&nbsp;&nbsp;&nbsp;&nbsp; | Type | Description | Default |
|--------|------|-------------|--------|
| &nbsp;`‑p,`<br>`‑‑pad`&nbsp; | flag | When concatenating columns, this flag will cause all records to appear. It will pad each row if other CSV data isn't long enough. |  |

<a name="rows-and-rowskey-option"></a>

## Rows And Rowskey Option [↩](#nav)

| &nbsp;&nbsp;&nbsp;&nbsp;&nbsp;Option&nbsp;&nbsp;&nbsp;&nbsp;&nbsp; | Type | Description | Default |
|--------|------|-------------|--------|
| &nbsp;`‑‑flexible`&nbsp; | flag | When concatenating rows, this flag turns off validation that the input and output CSVs have the same number of columns. This is faster, but may result in invalid CSV data. With rowskey, discard fields beyond each file's header. |  |

<a name="rowskey-options"></a>

## Rowskey Options [↩](#nav)

| &nbsp;&nbsp;&nbsp;&nbsp;&nbsp;Option&nbsp;&nbsp;&nbsp;&nbsp;&nbsp; | Type | Description | Default |
|--------|------|-------------|--------|
| &nbsp;`‑g,`<br>`‑‑group`&nbsp; | string | When concatenating with rowskey, you can specify a grouping value which will be used as the first column in the output. This is useful when you want to know which file a row came from. Valid values are 'fullpath', 'parentdirfname', 'parentdirfstem', 'fname', 'fstem' and 'none'. For a file at /data/2024/jan/sales.csv, 'fullpath' gives '/data/2024/jan/sales.csv', 'parentdirfname' gives 'jan/sales.csv', 'parentdirfstem' gives 'jan/sales', 'fname' gives 'sales.csv' and 'fstem' gives 'sales'. 'fullpath' and the parentdir kinds use the file's real location (symlinks and relative paths resolved), so the result does not depend on how the path was typed. Use a parentdir kind to tell apart same-named files in different directories. For a compressed input, 'fullpath' names the real file (/data/jan/sales.csv.sz, or /data/jan/2024.zip/sales.csv for an entry sales.csv in a zip archive). The other kinds treat it as if unpacked in place, so 'parentdirfname' gives jan/sales.csv and 2024/sales.csv. Piped stdin is named 'stdin.csv' ('&lt;stdin&gt;' for 'fullpath'). A new column will be added to the beginning of each row using --group-name. If 'none' is specified, no grouping column will be added. | `none` |
| &nbsp;`‑N,`<br>`‑‑group‑name`&nbsp; | string | When concatenating with rowskey, this flag provides the name for the new grouping column. | `file` |

<a name="common-options"></a>

## Common Options [↩](#nav)

| &nbsp;&nbsp;&nbsp;&nbsp;&nbsp;Option&nbsp;&nbsp;&nbsp;&nbsp;&nbsp; | Type | Description | Default |
|--------|------|-------------|--------|
| &nbsp;`‑h,`<br>`‑‑help`&nbsp; | flag | Display this message |  |
| &nbsp;`‑o,`<br>`‑‑output`&nbsp; | string | Write output to &lt;file&gt; instead of stdout. |  |
| &nbsp;`‑n,`<br>`‑‑no‑headers`&nbsp; | flag | When set, the first row will NOT be interpreted as column names. Note that this has no effect when concatenating columns. |  |
| &nbsp;`‑d,`<br>`‑‑delimiter`&nbsp; | string | The field delimiter for reading CSV data. Must be a single character. (default: ,) |  |

---
**Source:** [`src/cmd/cat.rs`](https://github.com/dathere/qsv/blob/master/src/cmd/cat.rs)
| **[Table of Contents](TableOfContents.md)** | **[README](../../README.md)**
