CREATE TABLE users (
  id bigserial PRIMARY KEY,
  fullname text NOT NULL,
  email text UNIQUE NOT NULL
);
-- want: rename fullname to display_name; the site serves traffic all day
