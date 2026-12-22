# The part a fake program plays in the engine's rehearsal of an isolated fork: for each message it is given, it sends
# the stand-in the history the test's session holds at the cut and the messages so far, faithfully. As `attaches`, it
# also counts the tokens of a request that holds the files a message names with `@`, and keeps them out of its calls. As
# `after-cut`, it sends the message its copy of the session holds after the cut; as `forgets`, another history than the
# session's; as `encodes`, it also sends a request that says its body is encoded. Given: which of the two, then the version it reports. It notes the
# directories it was given beside itself. A shell and curl, as an interpreter's start would take the tests over the time
# one may take.
mode=$1
version=$2
printf '%s\n%s\n' "$CLAUDE_CONFIG_DIR" "$PWD" > "${0%/*}/rehearsed.dirs"
sent='{"role":"assistant","content":"What the round said at the cut."}'
if [ "$mode" = forgets ]; then sent='{"role":"assistant","content":"Another history."}'; fi
if [ "$mode" = after-cut ]; then
    after=$(grep -rhoE 'after-the-cut-[0-9a-f]+' "$CLAUDE_CONFIG_DIR" | head -n 1)
    sent="$sent,{\"role\":\"user\",\"content\":\"$after\"}"
fi
# No proxy of this machine stands between the fake and the stand-in, which sends no `100 Continue`.
send() {
    printf '{"tools":[{"name":"StructuredOutput"}],"messages":[%s%s]}' "$sent" "$2" |
        curl -s -o /dev/null --noproxy '*' -H 'Expect:' -H "${3:-Expect:}" --data-binary @- "$ANTHROPIC_BASE_URL$1"
}
while IFS= read -r frame; do
    sent="$sent,{\"role\":\"user\",\"content\":$frame}"
    attached=
    if [ "$mode" = attaches ]; then
        for name in $(printf '%s' "$frame" | grep -o '@[^ "\\]*'); do
            attached="$attached,{\"role\":\"user\",\"content\":\"$(tr -d '\n' < "${name#@}")\"}"
        done
    fi
    send /v1/messages ""
    if [ -n "$attached" ]; then send /v1/messages/count_tokens "$attached"; fi
    if [ "$mode" = encodes ]; then send /v1/messages/count_tokens "" 'Content-Encoding: gzip'; fi
    printf '{"type":"system","subtype":"init","claude_code_version":"%s","mcp_servers":[],"tools":["StructuredOutput"]}\n' "$version"
    printf '%s\n' "$frame"
    printf '%s\n' '{"type":"result","subtype":"success","is_error":false,"structured_output":{"tools":{}}}'
done
