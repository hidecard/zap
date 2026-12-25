# {{name}}

A Zepa JSON API route handler, generated from the Zepa Studio `api`
template. `src/main.zp` defines a pure function:

```text
route(method, path, body) -> {"status": ..., "content_type": ..., "body": ...}
```

Routes:

| Method | Path      | Result                                  |
| ------ | --------- | --------------------------------------- |
| GET    | `/health` | 200, JSON body naming the service       |
| POST   | `/echo`   | 200, JSON body echoing the request body |
| GET    | `/tasks`  | 200, JSON body listing three tasks      |
| other  | known     | 405                                     |
| any    | unknown   | 404                                     |

## What this template does not do

It does not open a socket, listen on a port, or serve HTTP. There is a
host adapter boundary: something outside this template (a future Zepa
host/runtime feature or your own embedding code) must accept real HTTP
requests, call `route(method, path, body)`, and send the returned map
back as the response. Running the template only exercises `route()`
in-process and checks the results with `assert`.

## Run

```sh
zepa run src/main.zp
```

Expected output (the final line is the JSON encoding of the health
response map; its exact spacing and key order are the runtime's):

```text
{{name}} API routes (in-process demo)
GET /health ->
200
POST /echo ->
200
GET /tasks ->
200
GET /echo ->
405
GET /missing ->
404
All route checks passed!
{"status":200,"content_type":"application/json","body":"{\"ok\":true,\"service\":\"{{name}}\"}"}
```

## Test

```sh
zepa run tests/main_test.zp
```

Expected output:

```text
All tests passed!
```
