"""A converter from the engine's form of return to the strict subset `codex exec --output-schema` takes, its inverse,
and a validator of the keywords the form uses (t2, t8).

Whom it serves: the trials t2 and t8. It goes with the other scripts of this directory.
"""

import copy
import json


def to_strict(schema):
    if "anyOf" in schema:
        return {"anyOf": [to_strict(s) for s in schema["anyOf"]]}
    kind = schema.get("type")
    if kind == "object":
        props = schema.get("properties")
        extra = schema.get("additionalProperties")
        if props is None and isinstance(extra, dict):
            return {"type": "array", "items": {
                "type": "object", "properties": {"key": {"type": "string"}, "value": to_strict(extra)},
                "required": ["key", "value"], "additionalProperties": False}}
        props = props or {}
        required = set(schema.get("required") or [])
        out = {}
        for key, sub in props.items():
            strict = to_strict(sub)
            out[key] = strict if key in required else {"anyOf": [strict, {"type": "null"}]}
        return {"type": "object", "properties": out, "required": list(out), "additionalProperties": False}
    if kind == "array":
        return {"type": "array", "items": to_strict(schema["items"])}
    return {k: v for k, v in schema.items() if k in ("type", "enum")}


def depth(schema):
    """Levels of objects the schema nests (the service allows 10)."""
    if "anyOf" in schema:
        return max(depth(s) for s in schema["anyOf"])
    kind = schema.get("type")
    if kind == "object":
        return 1 + max([depth(s) for s in (schema.get("properties") or {}).values()] or [0])
    if kind == "array":
        return depth(schema["items"])
    return 0


def from_strict(value, schema):
    """Undo to_strict on a value the model gave: nulls of optional keys dropped, key-value arrays made maps."""
    if "anyOf" in schema:
        for branch in schema["anyOf"]:
            candidate = from_strict(value, branch)
            if not validate(candidate, branch):
                return candidate
        return value
    kind = schema.get("type")
    if kind == "object" and isinstance(value, (dict, list)):
        props = schema.get("properties")
        extra = schema.get("additionalProperties")
        if props is None and isinstance(extra, dict) and isinstance(value, list):
            keys = [item["key"] for item in value if isinstance(item, dict) and set(item) == {"key", "value"}
                    and isinstance(item["key"], str)]
            if len(keys) == len(value) and len(set(keys)) == len(keys):
                return {item["key"]: from_strict(item["value"], extra) for item in value}
            return value  # not the array of key and value the strict schema gives; validate says so
        if props is not None and isinstance(value, dict):
            required = set(schema.get("required") or [])
            out = {}
            for key, sub in props.items():
                if key in value and (value[key] is not None or key in required):
                    out[key] = from_strict(value[key], sub)
            for key in value:
                if key not in props:
                    out[key] = value[key]  # kept, so that validate sees a key the form does not have
            return out
    if kind == "array" and isinstance(value, list):
        return [from_strict(v, schema["items"]) for v in value]
    return value


def validate(value, schema, path="$"):
    """The errors of `value` against `schema`, for the keywords the engine's form uses."""
    errors = []
    if "anyOf" in schema:
        if not any(not validate(value, s, path) for s in schema["anyOf"]):
            errors.append("%s matches no branch of anyOf" % path)
        return errors
    kind = schema.get("type")
    kinds = {"object": dict, "array": list, "string": str, "boolean": bool, "integer": int, "number": (int, float)}
    if kind in kinds:
        ok = isinstance(value, kinds[kind]) and not (kind in ("integer", "number") and isinstance(value, bool))
        if not ok:
            return ["%s is not %s" % (path, kind)]
    if "enum" in schema and value not in schema["enum"]:
        errors.append("%s is not one of %s" % (path, schema["enum"]))
    if kind == "object":
        props = schema.get("properties") or {}
        for key in schema.get("required") or []:
            if key not in value:
                errors.append("%s lacks %s" % (path, key))
        extra = schema.get("additionalProperties")
        for key, sub in value.items():
            if key in props:
                errors += validate(sub, props[key], "%s.%s" % (path, key))
            elif isinstance(extra, dict):
                errors += validate(sub, extra, "%s.%s" % (path, key))
            elif extra is False:
                errors.append("%s has %s that the form does not" % (path, key))
        if "minProperties" in schema and len(value) < schema["minProperties"]:
            errors.append("%s has fewer than %d properties" % (path, schema["minProperties"]))
        if "maxProperties" in schema and len(value) > schema["maxProperties"]:
            errors.append("%s has more than %d properties" % (path, schema["maxProperties"]))
    if kind == "array":
        for i, item in enumerate(value):
            errors += validate(item, schema["items"], "%s[%d]" % (path, i))
    return errors


def _fill(schema, chosen, path):
    """A value of the strict shape for `schema`: an optional key is null unless its path is `chosen`, an array holds one
    element where its path is chosen and none otherwise."""
    if "anyOf" in schema:
        branches = [s for s in schema["anyOf"] if s.get("type") != "null"]
        if len(branches) != len(schema["anyOf"]):
            return _fill(branches[0], chosen, path) if path in chosen else None
        return _fill(branches[0], chosen, path)
    kind = schema.get("type")
    if kind == "object":
        return {key: _fill(sub, chosen, path + "." + key if path else key)
                for key, sub in (schema.get("properties") or {}).items()}
    if kind == "array":
        return [_fill(schema["items"], chosen, path)] if path in chosen else []
    if "enum" in schema:
        return schema["enum"][0]
    return {"string": "text", "boolean": True, "integer": 1, "number": 1}[kind]


def legal_and_broken(form):
    """For checking the validator itself (t2, t8): a message the model could hand back that fits `form` once undone, as
    text, and copies of it each broken in one way, as (name, text, a phrase the error found for that break must hold)."""
    chosen = {"outcome", "outcome.dealt_with", "outcome.protected_changes", "outcome.outputs", "outcome.outputs.code",
              "outcome.outputs.deep_needed", "outcome.outputs.i1_questions"}
    legal = _fill(to_strict(form), chosen, "")
    assert not validate(from_strict(legal, form), form), validate(from_strict(legal, form), form)

    def broken(change):
        value = copy.deepcopy(legal)
        change(value)
        return json.dumps(value)

    def put(path, new):
        def change(value):
            for key in path[:-1]:
                value = value[key]
            value[path[-1]] = new
        return change

    def drop(path):
        def change(value):
            for key in path[:-1]:
                value = value[key]
            del value[path[-1]]
        return change

    def append(path, new):
        def change(value):
            for key in path:
                value = value[key]
            value.append(new)
        return change

    outcome = ("outcome",)
    cases = [
        ("lacks_a_required_key", broken(drop(outcome + ("dealt_with",))), "$.outcome lacks dealt_with"),
        ("a_required_key_is_null", broken(put(outcome + ("dealt_with",), None)), "$.outcome.dealt_with is not array"),
        ("a_key_the_form_lacks", broken(put(outcome + ("surprise",), "x")), "$.outcome has surprise"),
        ("a_key_the_form_lacks_deeper", broken(put(outcome + ("outputs", "surprise"), "x")), "$.outcome.outputs has surprise"),
        ("a_value_outside_the_enum", broken(put(outcome + ("outputs", "deep_needed", "value"), "maybe")), "is not one of"),
        ("an_array_item_of_another_type", broken(append(outcome + ("dealt_with",), 1)), "$.outcome.dealt_with[1] is not string"),
        ("a_string_that_is_a_number", broken(put(outcome + ("outputs", "code"), 5)), "$.outcome.outputs.code is not string"),
        ("a_map_item_without_its_value", broken(put(outcome + ("protected_changes",), [{"key": "a.md"}])),
         "$.outcome.protected_changes is not object"),
        ("a_map_with_a_key_twice", broken(put(outcome + ("protected_changes",),
                                              [{"key": "a", "value": "x"}, {"key": "a", "value": "y"}])),
         "$.outcome.protected_changes is not object"),
        ("a_map_value_of_another_type", broken(put(outcome + ("protected_changes",), [{"key": "a", "value": 5}])),
         "$.outcome.protected_changes.a is not string"),
        ("an_item_of_neither_branch", broken(put(outcome + ("outputs", "i1_questions"), [{"name": "q"}])),
         "matches no branch of anyOf"),
        ("a_boolean_for_an_integer", broken(put(outcome + ("outputs", "i1_questions", 0, "recommends"), True)),
         "matches no branch of anyOf"),
        ("tools_and_outcome_both", broken(put(("tools",), {"query": None, "run_tests": None})), "has more than 1 properties"),
        ("neither_tools_nor_outcome", broken(put(("outcome",), None)), "has fewer than 1 properties"),
        ("not_an_object", json.dumps([1]), "$ is not object"),
        ("cut_short", json.dumps(legal)[:len(json.dumps(legal)) // 2], "not JSON"),
    ]
    return json.dumps(legal), cases
