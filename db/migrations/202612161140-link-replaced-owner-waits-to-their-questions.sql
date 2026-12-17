ALTER TABLE owner_wait_withdrawals
ADD COLUMN item_question INTEGER CHECK (item_question IS NULL OR item_question > 0);
