# only-mini-tool 脚本包格式说明

> 把这份说明交给 AI（或人），让它按这里的格式写出一个**脚本包**：一个 JSON 文件，在 only-mini-tool 的「脚本库 → 导入脚本」里选它就能直接导入并运行。
>
> 字段与规则以代码为准：`src-tauri/src/domain/script.rs` 的 `ScriptPackage` / `ScriptParamDef`，校验在 `src-tauri/src/services/scripts/validate.rs`。那边改了，这份文档要跟着改；`scriptPackageDoc.test.ts` 会检查这里提到的字段和模板。

## 1. 文件与导入

- 一个 `.json` 文件，UTF-8 编码，上限 4 MB。JSON 不支持注释，不要写 `//` 或 `/* */`。
- 导入永远是**新建**：同名脚本不会被覆盖，而是改成「原名 (2)」。
- 包里不带运行时路径、workspace、快捷键——这些是本机的东西；导入后跟随语言的默认运行时与全局默认 workspace。
- 另一条路：不写包，直接导入一个代码文件，按扩展名认语言，脚本没有参数。要让脚本带参数、带环境变量，就得写脚本包。

## 2. 顶层字段

| 字段 | 类型 | 必填 | 说明 |
|---|---|---|---|
| `format` | string | 是 | 固定 `"only-mini-tool/script"` |
| `version` | number | 是 | 固定 `1` |
| `name` | string | 是 | 脚本名，不能为空 |
| `description` | string | 是 | 一句话说明，显示在列表里；没有就给空字符串 |
| `language` | object | 是 | `{ "id": "<语言 id>" }`。内置语言只写 id（见文末）；自定义语言要在 `definition` 里带整份语言定义，目标机器没有这种语言时按它创建 |
| `timeoutMs` | number | 否 | 单个脚本的超时（毫秒），不写或 `null` 跟随全局默认；范围 1 秒到 24 小时 |
| `paramsSchema` | array | 是 | 参数定义的数组，没有参数就给 `[]`；每一项见第 3 节 |
| `env` | object | 是 | 运行时注入的环境变量，键和值都是字符串；没有就给 `{}`。密钥、令牌**不要**写在这里，声明成 `secret` 类型的参数，由用户在表单里填 |
| `body` | string | 是 | 脚本源码；换行用 `\n` 转义 |

## 3. 参数定义（`paramsSchema` 的每一项）

| 字段 | 类型 | 必填 | 说明 |
|---|---|---|---|
| `key` | string | 是 | 参数名，传给脚本时用。字母或下划线开头，只能含字母、数字、下划线，最长 64；同一个脚本里不能重复；语言定义的参数模块是 Python dataclass 时（内置语言里只有 Python）不能是 Python 关键字 |
| `label` | string | 是 | 表单上显示的名字 |
| `type` | string | 是 | 见下面的「类型」 |
| `passAs` | string | 是 | `arg` / `env` / `stdin` 之一，决定参数从哪条通道送进脚本；`secret` 不能选 `arg` |
| `required` | boolean | 否 | 是否必填，默认 `false` |
| `default` | string | 否 | 默认值，一律写成字符串。`number` 要能解析成数字且在范围内；`select` 必须是选项之一；`secret` 不能有 |
| `options` | string[] | 否 | `select` 的选项列表，不能为空、不能有空项 |
| `description` | string | 否 | 显示在输入框下方的说明 |
| `min` / `max` / `step` | number | 否 | `number` 的最小值、最大值、步长。`min` 不能大于 `max`，`step` 要大于 0；步长只影响输入框的上下箭头，不拦手动输入的值 |
| `pathMode` | string | 否 | `path` 类型专用：`file`（浏览按钮选文件）或 `dir`（选目录） |

### 类型（`type`）

| 值 | 含义 | 在脚本里是 |
|---|---|---|
| `string` | 单行文本 | 字符串 |
| `text` | 多行文本 | 字符串 |
| `number` | 数字，可配 `min` / `max` / `step` | 数字（走参数模块时）或字符串 |
| `boolean` | 开关 | 布尔（走参数模块时）；`arg` 通道只在为 true 时传 `--key`，`env` 通道是 `"1"` / `"0"` |
| `select` | 下拉，必须给 `options` | 字符串，值是选项之一 |
| `path` | 文件或目录的绝对路径 | 字符串（参数模块里是 `Path` 之类的路径类型） |
| `secret` | 掩码显示；不进运行历史与等效命令；不能走 `arg`，不能有 `default` | 字符串 |

### 通道（`passAs`）

见第 4 节。推荐优先用参数模块（第 5 节），它按参数定义直接给出带类型的值，不用自己解析通道。

## 4. 参数怎么送进脚本

- **`arg`（命令行）**：按 `paramsSchema` 里的顺序在命令行追加 `--key value`；`boolean` 只在为 true 时传 `--key`。Python 里用 `argparse`：`parser.add_argument("--limit", type=int)`，布尔配 `action="store_true"`。
- **`env`（环境变量）**：变量名是 `<前缀><KEY 大写>`，前缀在设置里（默认 `PARAM_`）。值全是字符串：`number` 是十进制文本，`boolean` 是 `"1"` / `"0"`。Python 里 `os.environ["PARAM_LIMIT"]`。
- **`stdin`（stdin JSON）**：把所有 `stdin` 参数写成一段 JSON 送进去，类型是原生类型（数字就是数字，布尔就是布尔）；没有 `stdin` 参数时脚本读到的是 `{}`。Python 里 `params = json.load(sys.stdin)`。
- **`secret`**：不能选 `arg`（会出现在进程的命令行里，人人可见），也不能带 `default`；不会写进运行历史和等效命令。
- `path` 的值是用户在表单里选的文件或目录的绝对路径；`text` 与 `secret` 在脚本里都是字符串。

## 5. 参数模块（推荐）

下列语言运行时会在脚本同目录生成 `onlytool_params` 模块，按参数定义给出带类型的值，不用自己解析通道。模块文件每次运行时生成，脚本包里不需要（也不该）带它。

| 语言 id | 引入 | 取值 |
|---|---|---|
| python | `from onlytool_params import params` | `params.key` |
| powershell | `. "$PSScriptRoot/onlytool_params.ps1"` | `$params.key` |
| javascript | `const params = require("./onlytool_params")` | `params.key` |
| lua | `local params = require("onlytool_params")` | `params.key` |
| bash | `source "$(dirname "$0")/onlytool_params.sh"` | `${params[key]}` |
| batch | `call "%~dp0onlytool_params.cmd"` | `%<前缀><key>%` |
| ruby | `require_relative "onlytool_params"` | `PARAMS[:key]` |
| php | `$params = require __DIR__ . '/onlytool_params.php';` | `$params["key"]` |
| perl | `my $params = do $ENV{ONLYTOOL_PARAMS};` | `$params->{key}` |
| r | `source(Sys.getenv("ONLYTOOL_PARAMS"))` | `params$key` |

Python 的参数模块是 frozen dataclass：`str`、`int` / `float`、`bool`、`Literal[选项]`、`Path`；可选的 `number` / `select` 没有默认值时留空即 `None`。Bash、批处理里全是字符串。

## 6. 模板（可直接导入）

一份能直接导入的最小脚本包：Python，一个命令行参数，一个环境变量。

```json
{
  "format": "only-mini-tool/script",
  "version": 1,
  "name": "示例：打招呼",
  "description": "按参数里的名字打招呼；演示命令行参数与环境变量两种传法",
  "language": { "id": "python" },
  "paramsSchema": [
    {
      "key": "name",
      "label": "称呼",
      "type": "string",
      "required": true,
      "passAs": "arg",
      "description": "要打招呼的对象"
    }
  ],
  "env": { "GREETING": "Hello" },
  "body": "import argparse\nimport os\n\nparser = argparse.ArgumentParser()\nparser.add_argument(\"--name\", required=True)\nargs = parser.parse_args()\nprint(f\"{os.environ.get('GREETING', 'Hello')}, {args.name}!\")\n"
}
```

## 7. 给 AI 的输出要求

1. 只输出**一个完整的 JSON 对象**，不加注释，不省略必填字段；`paramsSchema` 没有参数就给 `[]`，`env` 没有就给 `{}`。
2. `body` 里的换行写成 `\n`，字符串里的引号、反斜杠按 JSON 规则转义；不要把源码放进数组再拼接。
3. 写完自己检查一遍：`format` / `version` 原样；每个 `passAs` 是 `arg` / `env` / `stdin` 之一；`select` 带了 `options` 且 `default` 是选项之一；`number` 的 `default` 能解析且在范围内；`secret` 没有 `default` 也没有走 `arg`；`key` 不重复、不是 Python 关键字。
4. 密钥、令牌一律声明成 `secret` 参数，不写进 `env` 或 `default`。
5. 优先用参数模块取参（第 5 节）；语言没有参数模块时用 `env` 或 `arg`，并在 `description` 里写清每个参数的用途。

## 附：内置语言 id

`python`、`powershell`、`batch`、`bash`、`javascript`、`lua`、`ruby`、`php`、`perl`、`r`。

自定义语言以目标机器上「设置 → 语言」里的 id 为准；拿不准时在包里带上整份 `definition`。
