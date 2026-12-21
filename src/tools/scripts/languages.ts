/** 脚本库的语言相关静态资料：内置语言的文案键、新建模板与示例、编辑器高亮语言清单。
 *  语言定义本身存库（list_languages），运行时以库里的行为准；这里只放跟界面绑定的东西。
 *  模板正文里的注释就是给脚本作者看的传参契约，改通道规则时一并改。 */

import type { LanguageDef, ScriptParamDef } from "@/api/types";

/** `example` 是一种模板：各内置语言自带的小工具，连参数定义一起建进来 */
export type ScriptTemplate = "args" | "env" | "stdin" | "paramsModule" | "example" | "blank";

export const TEMPLATE_LABEL_KEYS: Record<ScriptTemplate, string> = {
  args: "scripts.templateArgs",
  env: "scripts.templateEnv",
  stdin: "scripts.templateStdin",
  paramsModule: "scripts.templateParamsModule",
  example: "scripts.templateExample",
  blank: "scripts.templateBlank",
};

const ARGS_NOTE = "参数经命令行传入：工具按参数定义拼装 --key value（boolean 仅 true 时传 --key）";
const ENV_NOTE = '参数经环境变量传入：工具注入 PARAM_<KEY 大写>（boolean 为 "1"/"0"）';

const PY = {
  args: `import argparse

# ${ARGS_NOTE}
parser = argparse.ArgumentParser()
parser.add_argument("--limit", type=int, default=10, help="示例参数")
parser.add_argument("--debug", action="store_true", help="布尔参数示例")
args = parser.parse_args()

print("limit =", args.limit, "debug =", args.debug)
`,
  env: `import os

# ${ENV_NOTE}
limit = int(os.environ.get("PARAM_LIMIT", "10"))
debug = os.environ.get("PARAM_DEBUG", "0") == "1"

print("limit =", limit, "debug =", debug)
`,
  stdin: `import json
import sys

# 参数经 stdin 传入：JSON 原生类型（int/float/bool/str），无参数时为 {}
params = json.load(sys.stdin)
limit = params.get("limit", 10)
debug = params.get("flag", False)

print("limit =", limit, "debug =", debug)
`,
  paramsModule: `from onlytool_params import params

# 参数模块（推荐）：工具按 schema 生成 dataclass 实例，import 即用——
# 类型原生（int/float/bool/Path/Literal），免手动取参。
print("name =", params.name)
print("types:", type(params.limit), type(params.debug))
`,
  blank: 'print("hello from only-mini-tool")\n',
};

const POWERSHELL = {
  args: `# ${ARGS_NOTE}
# param() 块直接绑定命名参数：--limit 10 对应 -Limit，[switch] 对应只传名字的布尔参数
param(
    [int]$limit = 10,
    [switch]$debug
)

Write-Host "limit = $limit, debug = $debug"
`,
  env: `# ${ENV_NOTE}
$limit = 10
if ($env:PARAM_LIMIT) { $limit = [int]$env:PARAM_LIMIT }
$debug = $env:PARAM_DEBUG -eq "1"

Write-Host "limit = $limit, debug = $debug"
`,
  stdin: `# 参数经 stdin 传入：JSON 原生类型，无参数时为 {}
$params = [Console]::In.ReadToEnd() | ConvertFrom-Json

Write-Host "limit = $($params.limit), debug = $($params.flag)"
`,
  paramsModule: `. "$PSScriptRoot\\onlytool_params.ps1"

# 参数模块（推荐）：工具按 schema 生成对象，dot-source 后即用，类型原生
Write-Host "name = $($params.name)"
Write-Host "limit = $($params.limit), debug = $($params.debug)"
`,
  blank: 'Write-Host "hello from only-mini-tool"\n',
};

const JAVASCRIPT = {
  args: `// ${ARGS_NOTE}
const args = process.argv.slice(2);
function option(name, fallback) {
  const i = args.indexOf("--" + name);
  return i === -1 ? fallback : (args[i + 1] ?? fallback);
}

const limit = Number(option("limit", 10));
const debug = args.includes("--debug");
console.log("limit =", limit, "debug =", debug);
`,
  env: `// ${ENV_NOTE}
const limit = Number(process.env.PARAM_LIMIT ?? "10");
const debug = process.env.PARAM_DEBUG === "1";

console.log("limit =", limit, "debug =", debug);
`,
  stdin: `const fs = require("node:fs");

// 参数经 stdin 传入：JSON 原生类型（int/float/bool/str），无参数时为 {}
const params = JSON.parse(fs.readFileSync(0, "utf8") || "{}");

console.log("limit =", params.limit, "debug =", params.flag);
`,
  paramsModule: `const params = require("./onlytool_params");

// 参数模块（推荐）：工具按 schema 生成对象，require 即用，类型原生
console.log("name =", params.name);
console.log("limit =", params.limit, "debug =", params.debug);
`,
  blank: 'console.log("hello from only-mini-tool");\n',
};

const LUA = {
  args: `-- ${ARGS_NOTE}
local function option(name, fallback)
  for i = 1, #arg do
    if arg[i] == "--" .. name then
      return arg[i + 1] or fallback
    end
  end
  return fallback
end

local limit = tonumber(option("limit", "10"))
local debug = option("debug", "false") == "true"
print("limit =", limit, "debug =", debug)
`,
  env: `-- ${ENV_NOTE}
local limit = tonumber(os.getenv("PARAM_LIMIT") or "10")
local debug = os.getenv("PARAM_DEBUG") == "1"

print("limit =", limit, "debug =", debug)
`,
  paramsModule: `local params = require("onlytool_params")

-- 参数模块（推荐）：工具按 schema 生成 table，require 即用，类型原生
print("name =", params.name)
print("limit =", params.limit, "debug =", params.debug)
`,
  blank: 'print("hello from only-mini-tool")\n',
};

const BASH = {
  args: `# ${ARGS_NOTE}
limit=10
debug=false
while [ $# -gt 0 ]; do
  case "$1" in
    --limit) limit="$2"; shift 2 ;;
    --debug) debug=true; shift ;;
    *) shift ;;
  esac
done

echo "limit = $limit, debug = $debug"
`,
  env: `# ${ENV_NOTE}
limit="\${PARAM_LIMIT:-10}"
debug="\${PARAM_DEBUG:-0}"

echo "limit = $limit, debug = $debug"
`,
  paramsModule: `source "$(dirname "$0")/onlytool_params.sh"

# 参数模块（推荐）：工具按 schema 生成关联数组，source 后即用，值全部是字符串
echo "name = \${params[name]}"
echo "limit = \${params[limit]}, debug = \${params[debug]}"
`,
  blank: 'echo "hello from only-mini-tool"\n',
};

const BATCH = {
  args: `@echo off
rem ${ARGS_NOTE}
set "limit=10"
set "debug=false"
:parse
if "%~1" == "" goto run
if "%~1" == "--limit" (set "limit=%~2" & shift & shift & goto parse)
if "%~1" == "--debug" (set "debug=true" & shift & goto parse)
shift
goto parse
:run
echo limit = %limit%, debug = %debug%
`,
  env: `@echo off
rem ${ENV_NOTE}
if "%PARAM_LIMIT%" == "" (set "limit=10") else (set "limit=%PARAM_LIMIT%")
if "%PARAM_DEBUG%" == "1" (set "debug=true") else (set "debug=false")

echo limit = %limit%, debug = %debug%
`,
  paramsModule: `@echo off
@call "%~dp0onlytool_params.cmd"

rem 参数模块（推荐）：工具按 schema 生成变量，call 后即用，值全部是字符串
rem 变量名 = 参数环境变量前缀 + key（默认 PARAM_）
echo name = %PARAM_name%
echo limit = %PARAM_limit%, debug = %PARAM_debug%
`,
  blank: "@echo off\necho hello from only-mini-tool\n",
};

const RUBY = {
  args: `# ${ARGS_NOTE}
STDOUT.sync = true # 输出即时刷出（接管道时默认会攒到结束）
require "optparse"

options = { limit: 10, debug: false }
OptionParser.new do |opts|
  opts.on("--limit N") { |value| options[:limit] = value.to_i }
  opts.on("--debug") { options[:debug] = true }
end.parse!

puts "limit = #{options[:limit]}, debug = #{options[:debug]}"
`,
  env: `# ${ENV_NOTE}
STDOUT.sync = true # 输出即时刷出（接管道时默认会攒到结束）
limit = Integer(ENV.fetch("PARAM_LIMIT", "10"))
debug = ENV["PARAM_DEBUG"] == "1"

puts "limit = #{limit}, debug = #{debug}"
`,
  stdin: `require "json"
STDOUT.sync = true # 输出即时刷出（接管道时默认会攒到结束）

# 参数经 stdin 传入：JSON 原生类型，无参数时为 {}
params = JSON.parse(STDIN.read)
limit = params.fetch("limit", 10)
debug = params.fetch("flag", false)

puts "limit = #{limit}, debug = #{debug}"
`,
  paramsModule: `require_relative "onlytool_params"
STDOUT.sync = true # 输出即时刷出（接管道时默认会攒到结束）

# 参数模块（推荐）：工具按 schema 生成冻结的 Hash，类型原生；PARAMS[:key] 取值
puts "name = #{PARAMS[:name]}"
puts "limit = #{PARAMS[:limit]}, debug = #{PARAMS[:debug]}"
`,
  blank: 'puts "hello from only-mini-tool"\n',
};

const PHP = {
  args: `<?php
// ${ARGS_NOTE}
$limit = 10;
$debug = false;
for ($i = 1; $i < $argc; $i++) {
    if ($argv[$i] === "--limit") { $limit = (int) $argv[++$i]; }
    elseif ($argv[$i] === "--debug") { $debug = true; }
}

echo "limit = $limit, debug = " . var_export($debug, true) . "\\n";
`,
  env: `<?php
// ${ENV_NOTE}
$limit = (int) (getenv("PARAM_LIMIT") ?: "10");
$debug = getenv("PARAM_DEBUG") === "1";

echo "limit = $limit, debug = " . var_export($debug, true) . "\\n";
`,
  stdin: `<?php
// 参数经 stdin 传入：JSON 原生类型，无参数时为 {}
$params = json_decode(stream_get_contents(STDIN) ?: "{}", true);
$limit = $params["limit"] ?? 10;
$debug = $params["flag"] ?? false;

echo "limit = $limit, debug = " . var_export($debug, true) . "\\n";
`,
  paramsModule: `<?php
$params = require __DIR__ . "/onlytool_params.php";

// 参数模块（推荐）：工具按 schema 生成数组，require 即用，类型原生
echo "name = " . $params["name"] . "\\n";
echo "limit = " . $params["limit"] . ", debug = " . var_export($params["debug"], true) . "\\n";
`,
  blank: '<?php\necho "hello from only-mini-tool\\n";\n',
};

const PERL = {
  args: `# ${ARGS_NOTE}
$| = 1;  # 输出即时刷出（接管道时默认会攒到结束）
my ($limit, $debug) = (10, 0);
while (defined(my $arg = shift @ARGV)) {
    $limit = shift @ARGV if $arg eq "--limit";
    $debug = 1 if $arg eq "--debug";
}

print "limit = $limit, debug = ", ($debug ? "true" : "false"), "\\n";
`,
  env: `# ${ENV_NOTE}
$| = 1;  # 输出即时刷出（接管道时默认会攒到结束）
my $limit = $ENV{PARAM_LIMIT} // 10;
my $debug = ($ENV{PARAM_DEBUG} // "0") eq "1";

print "limit = $limit, debug = ", ($debug ? "true" : "false"), "\\n";
`,
  stdin: `use JSON::PP;
$| = 1;  # 输出即时刷出（接管道时默认会攒到结束）

# 参数经 stdin 传入：JSON 原生类型，无参数时为 {}
my $params = decode_json(do { local $/; <STDIN> } // "{}");
my $limit = $params->{limit} // 10;
my $debug = $params->{flag} ? "true" : "false";

print "limit = $limit, debug = $debug\\n";
`,
  paramsModule: `my $params = do $ENV{ONLYTOOL_PARAMS};
$| = 1;  # 输出即时刷出（接管道时默认会攒到结束）

# 参数模块（推荐）：工具按 schema 生成哈希引用，一行引入即用，类型原生
print "name = $params->{name}\\n";
print "limit = $params->{limit}, debug = ", ($params->{debug} ? "true" : "false"), "\\n";
`,
  blank: 'print "hello from only-mini-tool\\n";\n',
};

const R = {
  args: `# ${ARGS_NOTE}
args <- commandArgs(trailingOnly = TRUE)

option <- function(name, fallback) {
  i <- match(paste0("--", name), args)
  if (is.na(i)) fallback else args[i + 1]
}

limit <- as.integer(option("limit", "10"))
debug <- "--debug" %in% args

cat("limit =", limit, "debug =", debug, "\\n")
`,
  env: `# ${ENV_NOTE}
limit <- as.integer(Sys.getenv("PARAM_LIMIT", "10"))
debug <- Sys.getenv("PARAM_DEBUG") == "1"

cat("limit =", limit, "debug =", debug, "\\n")
`,
  paramsModule: `source(Sys.getenv("ONLYTOOL_PARAMS"))

# 参数模块（推荐）：工具按 schema 生成列表，source 后即用，类型原生
cat("name =", params$name, "\\n")
cat("limit =", params$limit, "debug =", params$debug, "\\n")
`,
  blank: 'cat("hello from only-mini-tool\\n")\n',
};

/** 各内置语言的模板（没有 stdin JSON 的语言不给 stdin 模板）；自定义语言没有约定可依，只有空白。 */
const TEMPLATES: Record<string, Partial<Record<Exclude<ScriptTemplate, "blank">, string>>> = {
  python: PY,
  powershell: POWERSHELL,
  javascript: JAVASCRIPT,
  lua: LUA,
  bash: BASH,
  batch: BATCH,
  ruby: RUBY,
  php: PHP,
  perl: PERL,
  r: R,
};

const BLANK_BY_LANGUAGE: Record<string, string> = {
  python: PY.blank,
  powershell: POWERSHELL.blank,
  javascript: JAVASCRIPT.blank,
  lua: LUA.blank,
  bash: BASH.blank,
  batch: BATCH.blank,
  ruby: RUBY.blank,
  php: PHP.blank,
  perl: PERL.blank,
  r: R.blank,
};

/** 内置语言的界面文案键。显示名存库是英文，界面按 id 取本地化文案。 */
export const BUILT_IN_LABEL_KEYS: Record<string, string> = {
  python: "scripts.langPython",
  powershell: "scripts.langPowershell",
  batch: "scripts.langBatch",
  bash: "scripts.langBash",
  javascript: "scripts.langJavascript",
  lua: "scripts.langLua",
  ruby: "scripts.langRuby",
  php: "scripts.langPhp",
  perl: "scripts.langPerl",
  r: "scripts.langR",
};

export type Translate = (key: string) => string;

/** 语言的显示名：内置语言走本地化文案，自定义语言用它自己填的显示名。 */
export function languageLabel(def: LanguageDef, t: Translate): string {
  const key = BUILT_IN_LABEL_KEYS[def.id];
  return key && def.builtIn ? t(key) : def.label;
}

/** 某种语言新建脚本时可选的模板：示例与空白收尾。 */
export function templatesFor(languageId: string): ScriptTemplate[] {
  const keys = Object.keys(TEMPLATES[languageId] ?? {}).filter((key) => key !== "blank");
  const own = keys as ScriptTemplate[];
  return EXAMPLES[languageId] ? [...own, "example", "blank"] : [...own, "blank"];
}

export function templateBody(languageId: string, template: ScriptTemplate): string {
  if (template === "blank") return BLANK_BY_LANGUAGE[languageId] ?? "";
  if (template === "example") return EXAMPLES[languageId]?.body ?? "";
  return TEMPLATES[languageId]?.[template] ?? "";
}

export interface ScriptExample {
  /** 文案键前缀：name / description 与各参数的 label 都在 `scripts.example.<id>` 下 */
  id: string;
  body: string;
  paramsSchema: ScriptParamDef[];
}

/** 内置语言的示例：读左栏表单里的参数做一件小事，加进来就能跑，也是照着改的起点。
 *  参数都经参数模块取（各语言的推荐通道），没有的语言不给示例。 */
const EXAMPLES: Record<
  string,
  { id: string; body: string; params: (t: Translate) => ScriptParamDef[] }
> = {
  python: {
    id: "largestFiles",
    body: `from onlytool_params import params

# 参数来自左栏的表单：params.dir 是 Path，params.count 是数字，params.unit 是下拉选项
if not params.dir.is_dir():
    raise SystemExit(f"不是目录：{params.dir}")

sizes = []
for path in params.dir.rglob("*"):
    try:
        if path.is_file():
            sizes.append((path.stat().st_size, path))
    except OSError:
        pass  # 没权限的文件跳过

unit = {"KB": 1024, "MB": 1024**2, "GB": 1024**3}.get(params.unit, 1024**2)
# 只比大小：两个文件一样大时，Path 之间没有大小关系
sizes.sort(key=lambda item: item[0], reverse=True)
for size, path in sizes[: int(params.count or 10)]:
    print(f"{size / unit:9.1f} {params.unit}  {path}")
`,
    params: largestFilesParams,
  },
  powershell: {
    id: "largestFiles",
    body: `. "$PSScriptRoot\\onlytool_params.ps1"

# 参数来自左栏的表单：$params.dir 是路径，$params.count 是数字，$params.unit 是下拉选项
if (-not (Test-Path -LiteralPath $params.dir -PathType Container)) {
    Write-Error "不是目录：$($params.dir)"
    exit 1
}

$count = if ($params.count) { [int]$params.count } else { 10 }
$unit = @{ KB = 1KB; MB = 1MB; GB = 1GB }[$params.unit]
Get-ChildItem -LiteralPath $params.dir -Recurse -File -ErrorAction SilentlyContinue |
    Sort-Object Length -Descending |
    Select-Object -First $count |
    ForEach-Object { "{0,9:N1} {1}  {2}" -f ($_.Length / $unit), $params.unit, $_.FullName }
`,
    params: largestFilesParams,
  },
  javascript: {
    id: "largestFiles",
    body: `const fs = require("node:fs");
const path = require("node:path");

const params = require("./onlytool_params");

// 参数来自左栏的表单：params.dir 是字符串，params.count 是数字，params.unit 是下拉选项
if (!params.dir || !fs.statSync(params.dir, { throwIfNoEntry: false })?.isDirectory()) {
  console.error(\`不是目录：\${params.dir}\`);
  process.exit(1);
}

const unit = { KB: 1024, MB: 1024 ** 2, GB: 1024 ** 3 }[params.unit] ?? 1024 ** 2;
const files = [];
walk(params.dir, files);
files.sort((a, b) => b[0] - a[0]);
for (const [size, full] of files.slice(0, params.count || 10)) {
  console.log(\`\${(size / unit).toFixed(1).padStart(9)} \${params.unit}  \${full}\`);
}

function walk(dir, out) {
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    try {
      if (entry.isDirectory()) walk(full, out);
      else if (entry.isFile()) out.push([fs.statSync(full).size, full]);
    } catch {
      // 没权限的跳过
    }
  }
}
`,
    params: largestFilesParams,
  },
  bash: {
    id: "largestFiles",
    body: `source "$(dirname "$0")/onlytool_params.sh"

# 参数来自左栏的表单：\${params[key]} 全部是字符串
dir="\${params[dir]}"
count="\${params[count]:-10}"
case "\${params[unit]}" in
  KB) unit=1024 ;;
  GB) unit=$((1024 * 1024 * 1024)) ;;
  *) unit=$((1024 * 1024)) ;;
esac

[ -d "$dir" ] || { echo "不是目录：$dir" >&2; exit 1; }

# 每个文件一行「大小<TAB>路径」，按大小倒序取前 count 个
find "$dir" -type f -printf '%s\\t%p\\n' 2>/dev/null |
  sort -rn | head -n "$count" |
  awk -F '\\t' -v unit="$unit" -v name="\${params[unit]}" '{ printf "%9.1f %s  %s\\n", $1 / unit, name, $2 }'
`,
    params: largestFilesParams,
  },
  batch: {
    id: "countFiles",
    body: `@echo off
@call "%~dp0onlytool_params.cmd"
rem 参数来自左栏的表单：变量名 = PARAM_ + 参数 key

if "%PARAM_dir%"=="" (
  echo 请填写目录
  exit /b 1
)

set /a total=0
for /r "%PARAM_dir%" %%f in (%PARAM_pattern%) do set /a total+=1
echo 文件数：%total%
`,
    params: (t) => [
      pathParam("dir", t("scripts.example.countFiles.dir"), true),
      {
        key: "pattern",
        label: t("scripts.example.countFiles.pattern"),
        type: "string",
        required: false,
        default: "*",
        options: [],
        passAs: "env",
      },
    ],
  },
  lua: {
    id: "duplicateLines",
    body: `local params = require("onlytool_params")

-- 参数来自左栏的表单：params.file 是字符串
-- 按出现顺序列出文本里重复的行，以及各出现了几次

local counts = {}
local order = {}
for line in io.lines(params.file) do
  if counts[line] == nil then
    order[#order + 1] = line
  end
  counts[line] = (counts[line] or 0) + 1
end

local found = 0
for _, line in ipairs(order) do
  local n = counts[line]
  if n > 1 then
    found = found + 1
    print(string.format("%4d  %s", n, line))
  end
end
print(string.format("重复的行：%d", found))
`,
    params: (t) => [
      {
        key: "file",
        label: t("scripts.example.duplicateLines.file"),
        type: "path",
        pathMode: "file",
        required: true,
        options: [],
        passAs: "env",
      },
    ],
  },
  ruby: {
    id: "duplicateLines",
    body: `require_relative "onlytool_params"

# 参数来自左栏的表单：PARAMS[:file] 是字符串
# 按出现顺序列出文本里重复的行，以及各出现了几次

counts = Hash.new(0)
order = []
File.foreach(PARAMS[:file], encoding: "UTF-8") do |line|
  line = line.chomp
  order << line if counts[line].zero?
  counts[line] += 1
end

found = 0
order.each do |line|
  n = counts[line]
  next if n < 2

  found += 1
  puts format("%4d  %s", n, line)
end
puts "重复的行：#{found}"
`,
    params: (t) => [
      {
        key: "file",
        label: t("scripts.example.duplicateLines.file"),
        type: "path",
        pathMode: "file",
        required: true,
        options: [],
        passAs: "env",
      },
    ],
  },
  php: {
    id: "duplicateLines",
    body: `<?php
$params = require __DIR__ . "/onlytool_params.php";

// 参数来自左栏的表单：$params["file"] 是字符串
// 按出现顺序列出文本里重复的行，以及各出现了几次

$counts = [];
$order = [];
foreach (file($params["file"], FILE_IGNORE_NEW_LINES) as $line) {
    if (!isset($counts[$line])) {
        $order[] = $line;
    }
    $counts[$line] = ($counts[$line] ?? 0) + 1;
}

$found = 0;
foreach ($order as $line) {
    $n = $counts[$line];
    if ($n < 2) {
        continue;
    }
    $found++;
    printf("%4d  %s\\n", $n, $line);
}
echo "重复的行：{$found}\\n";
`,
    params: (t) => [
      {
        key: "file",
        label: t("scripts.example.duplicateLines.file"),
        type: "path",
        pathMode: "file",
        required: true,
        options: [],
        passAs: "env",
      },
    ],
  },
  perl: {
    id: "duplicateLines",
    body: `my $params = do $ENV{ONLYTOOL_PARAMS};

# 参数来自左栏的表单：$params->{file} 是字符串
# 按出现顺序列出文本里重复的行，以及各出现了几次

my (%count, @order);
open(my $fh, "<", $params->{file}) or die "打不开 $params->{file}: $!";
while (my $line = <$fh>) {
    chomp $line;
    push @order, $line unless $count{$line}++;
}
close $fh;

my $found = 0;
for my $line (@order) {
    my $n = $count{$line};
    next if $n < 2;

    $found++;
    printf "%4d  %s\\n", $n, $line;
}
print "重复的行：$found\\n";
`,
    params: (t) => [
      {
        key: "file",
        label: t("scripts.example.duplicateLines.file"),
        type: "path",
        pathMode: "file",
        required: true,
        options: [],
        passAs: "env",
      },
    ],
  },
  r: {
    id: "duplicateLines",
    body: `source(Sys.getenv("ONLYTOOL_PARAMS"))

# 参数来自左栏的表单：params$file 是字符串
# 按出现顺序列出文本里重复的行，以及各出现了几次

lines <- readLines(params$file)
counts <- table(lines)
order <- unique(lines)
dups <- order[counts[order] > 1]

for (line in dups) {
  cat(sprintf("%4d  %s\\n", counts[[line]], line))
}
cat(sprintf("重复的行：%d\\n", length(dups)))
`,
    params: (t) => [
      {
        key: "file",
        label: t("scripts.example.duplicateLines.file"),
        type: "path",
        pathMode: "file",
        required: true,
        options: [],
        passAs: "env",
      },
    ],
  },
};

function pathParam(key: string, label: string, required: boolean): ScriptParamDef {
  return { key, label, type: "path", pathMode: "dir", required, options: [], passAs: "env" };
}

/** 「目录里最大的文件」的参数：目录、数量、单位 */
function largestFilesParams(t: Translate): ScriptParamDef[] {
  const base = "scripts.example.largestFiles";
  return [
    pathParam("dir", t(`${base}.dir`), true),
    {
      key: "count",
      label: t(`${base}.count`),
      type: "number",
      required: false,
      default: "10",
      options: [],
      passAs: "env",
    },
    {
      key: "unit",
      label: t(`${base}.unit`),
      type: "select",
      required: false,
      default: "MB",
      options: ["KB", "MB", "GB"],
      passAs: "env",
    },
  ];
}

export function exampleFor(languageId: string, t: Translate): ScriptExample | undefined {
  const example = EXAMPLES[languageId];
  return example && { id: example.id, body: example.body, paramsSchema: example.params(t) };
}

/** 示例的名字：模板下拉里显示，也当新建时的默认名 */
export function exampleName(languageId: string, t: Translate): string | undefined {
  const id = EXAMPLES[languageId]?.id;
  return id && t(`scripts.example.${id}.name`);
}
/** 语言定义的 editorLanguage 可填的值：Monaco 0.52 自带的轻量语法包，加载表见 monacoLoader。 */
export const EDITOR_LANGUAGES = [
  "bat",
  "cpp",
  "csharp",
  "css",
  "dart",
  "dockerfile",
  "go",
  "graphql",
  "html",
  "ini",
  "java",
  "javascript",
  "kotlin",
  "lua",
  "markdown",
  "mysql",
  "php",
  "powershell",
  "python",
  "r",
  "ruby",
  "rust",
  "shell",
  "sql",
  "swift",
  "typescript",
  "xml",
  "yaml",
];

/** 编辑器高亮用的 Monaco 语言 id；没填就是纯文本。 */
export function editorLanguageOf(def: LanguageDef | undefined): string {
  return def?.editorLanguage || "plaintext";
}
