-- Forward-only migration 0012: persist per-message agent_key so each assistant bubble
-- retains the identity and PFP of the agent who authored it (Juno, Atlas, Nova, etc.).
ALTER TABLE messages ADD COLUMN agent_key TEXT;
