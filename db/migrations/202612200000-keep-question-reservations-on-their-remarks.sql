ALTER TABLE remarks ADD COLUMN reservation TEXT
    CHECK (reservation IN ('project_rule', 'owner_decision', 'no_longer_reserved'));
