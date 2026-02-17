# Phase 04 Observability Profile Split Report

console opt-in input: `<unset>`

| profile | format | console_enabled | console_source | console_endpoint | layers |
| --- | --- | --- | --- | --- | --- |
| production | json | false | none | none | env_filter, fmt_json |
| debug | pretty | true | debug-profile | 127.0.0.1:6669 | env_filter, fmt_pretty, console_subscriber |
| chaos | pretty | false | none | none | env_filter, fmt_pretty |
| introspection | pretty | false | none | none | env_filter, fmt_pretty |
